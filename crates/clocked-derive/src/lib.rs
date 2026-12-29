//! `#[derive(Part)]` makes one part of a struct of parts, or of an enum of parts.
//!
//! **A struct** is the routed product of its fields. An event names the one field it is for, so the input is a sum of
//! the fields' events, the output a sum of their outputs, and the reading the record of their readings. Each field is
//! lent its own part of the store through a getter written on it.
//!
//! ```ignore
//! #[derive(Part)]
//! #[part(clock = Events, lent = AddLent, derive(Debug, Clone, PartialEq))]
//! pub struct AddSheet {
//!     #[part(lent = |l: &AddLent| FieldLent { label: "What", text: &l.draft.body })]
//!     body: Field,
//!     #[part(lent = |l: &AddLent| ChoiceLent { options: &l.groups, chosen: l.draft.group })]
//!     group: Choice<GroupId>,
//! }
//! ```
//!
//! writes two shapes, generic in one type for each field:
//!
//! - `AddSheetField<Body, Group>`, an enum holding one field's value, `Body(Body)` or `Group(Group)`;
//! - `AddSheetFields<Body, Group>`, a struct holding every field's value, `{ body: Body, group: Group }`.
//!
//! `AddSheetEv`, `AddSheetOut` and `AddSheetReading` name the shapes at the fields' events, outputs and readings, and
//! `derive(..)` is put on the shapes, so a derived trait is asked of those types and nothing else. It writes the
//! getters `AddSheet::lent_body` and `AddSheet::lent_group`, and `Circuit`, `Readout`, `Reset` and `Part` for
//! `AddSheet`, whose lent store is `&AddLent`.
//!
//! **An enum** whose variants each hold one part is their sum: its state is the part of the variant it is in. It writes
//! one shape, `SheetVariant<..>`, and `SheetEv`, `SheetOut` and `SheetReading` name it at the variants' events,
//! outputs and readings. An event for the variant the sum is in steps that variant's part; an event for another
//! variant steps nothing, and answers `Err(Gone)`. A change of variant is the owner's: it assigns a new value.
//!
//! **`#[derive(Views)]`**, beside `#[derive(Part)]`, places each child's view (`viewtree::View`) in its owner's events.
//! On a struct it writes `AddSheet::views(&self, &AddLent) -> AddSheetViews`, the record of the fields' views, each
//! mapped once by its field's variant, for the owner to place. On an enum it writes `View`: the view of the variant it
//! is in, mapped by that variant.
//!
//! **A struct on every tick**, `#[part(clock = Audio, every_tick)]`, is the product that steps every field once a tick,
//! as a block of audio or a frame needs: no event names a field, and no store is lent, so it takes no `lent`. Its
//! input is the record of its fields' inputs, its output the record of their outputs, and its reading the record of
//! their readings, all one generic shape `AddSheetFields<Body, Group>`. `AddSheetIn<'tick>`, `AddSheetOut` and
//! `AddSheetReading` name it at the fields' inputs, outputs and readings. It writes `Circuit`, `Readout` and `Reset`,
//! and not `Part`, since a `Part` takes one event. A missing field is a missing field of the input record.
//!
//! **A struct whose parts hear each other** says on each field what it is given, `#[part(from(..))]`: inputs, fields
//! above it, or functions of them. The type names its inputs and its answer:
//!
//! ```ignore
//! #[derive(Part)]
//! #[part(clock = Audio, every_tick, input(dry: f32), out = |dry, echo| -> f32 { dry + echo })]
//! pub struct Echo {
//!     #[part(from(|dry, echo| dry + 0.5 * echo, dry))]
//!     mix: Gate,
//!     #[part(from(mix))]
//!     echo: Line,
//! }
//! ```
//!
//! The step is these equations in the order of the fields. A part that is given one value takes it as it is, one that
//! is given several takes a tuple, and `from()` takes `()`. It writes `Circuit` alone, whose input is the one input,
//! or a tuple of them in their order, and whose [`wiring`] is read from the same text as the step. An input's type may
//! borrow for `'tick`. A part that hears one below it or itself, an input that nobody hears, a part that nobody hears
//! and that gives anything but `()`, and a function that uses a wire it does not name do not compile. A value that several hear is `Copy`.
//!
//! [`wiring`]: ../clocked/trait.Circuit.html#method.wiring
//!
//! In a type with generics, build and match through the shapes (`AddSheetField::Body`), since a projection in an alias
//! cannot be inferred back.

mod wired;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Data, DeriveInput, Error, ExprClosure, Fields, GenericParam, Generics, Ident, Path,
    Result, Token, Type, Visibility,
};

/// The part a struct or enum of parts makes: see the crate's documentation.
#[proc_macro_derive(Part, attributes(part))]
pub fn derive_part(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    Parsed::parse(&input)
        .map_or_else(Error::into_compile_error, |parsed| match parsed {
            Parsed::Routed(composite) => composite.part(),
            Parsed::Every(every) => every.part(),
            Parsed::Wired(wired) => wired.part(),
        })
        .into()
}

/// The views of a struct or enum of parts: see the crate's documentation.
#[proc_macro_derive(Views, attributes(part))]
pub fn derive_views(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    Parsed::parse(&input)
        .and_then(|parsed| match parsed {
            Parsed::Routed(composite) => Ok(composite.views()),
            Parsed::Every(_) | Parsed::Wired(_) => Err(Error::new_spanned(
                &input.ident,
                "#[derive(Views)] takes a routed part: a struct on every tick has no events to place",
            )),
        })
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// A declaration read as one of the forms it can take.
enum Parsed {
    Routed(Box<Composite>),
    Every(Box<Every>),
    Wired(Box<wired::Wired>),
}

impl Parsed {
    fn parse(input: &DeriveInput) -> Result<Self> {
        let container = container(input)?;
        let wires = !container.inputs.is_empty() || container.out.is_some();
        match container.form {
            Form::Routed if wires => Err(Error::new_spanned(
                &input.ident,
                "`input` and `out` go with `every_tick`",
            )),
            Form::Routed => Composite::parse(input, container).map(|c| Self::Routed(Box::new(c))),
            Form::EveryTick if wires || hears(input) => {
                wired::Wired::parse(input, container).map(|w| Self::Wired(Box::new(w)))
            }
            Form::EveryTick => Every::parse(input, container).map(|e| Self::Every(Box::new(e))),
        }
    }
}

/// Whether some field has a `#[part(..)]`, which on every tick says what it hears.
fn hears(input: &DeriveInput) -> bool {
    let Data::Struct(data) = &input.data else {
        return false;
    };
    let mut attributes = data.fields.iter().flat_map(|field| &field.attrs);
    attributes.any(|attr| attr.path().is_ident("part"))
}

/// A struct of circuits stepped every tick, read from its declaration: the names it gives, its clock and its fields.
struct Every {
    name: Ident,
    vis: Visibility,
    generics: Generics,
    clock: Type,
    derives: Vec<Path>,
    /// Each field's name, the type parameter that stands for its value in the shapes, and its circuit's type.
    fields: Vec<(Ident, Ident, Type)>,
}

/// A struct or enum of parts, read from its declaration: the names it gives, its clock and lent store, and its
/// children.
struct Composite {
    name: Ident,
    vis: Visibility,
    generics: Generics,
    clock: Type,
    lent: Type,
    derives: Vec<Path>,
    kind: Kind,
    children: Vec<Child>,
}

enum Kind {
    /// A struct: every field at once.
    Product,
    /// An enum: one variant at a time.
    Sum,
}

/// A field or a variant: the name it is reached by, the tag of its events and outputs, its getter's name, the type
/// of its part, and its getter.
struct Child {
    member: Ident,
    tag: Ident,
    getter_name: Ident,
    ty: Type,
    getter: ExprClosure,
}

impl Composite {
    fn parse(input: &DeriveInput, container: Container) -> Result<Self> {
        let Container {
            clock,
            lent,
            derives,
            ..
        } = container;
        let clock = clock.ok_or_else(|| missing(input, "clock"))?;
        let lent = lent.ok_or_else(|| missing(input, "lent"))?;
        let refused = |why: &str| Err(Error::new_spanned(&input.ident, why));
        let (kind, children) = match &input.data {
            Data::Struct(data) => {
                let Fields::Named(fields) = &data.fields else {
                    return refused(
                        "#[derive(Part)] takes a struct with named fields: each field's name names its events",
                    );
                };
                let children = fields
                    .named
                    .iter()
                    .map(|field| {
                        let name = field.ident.clone().expect("a named field has a name");
                        Ok(Child {
                            tag: Ident::new(&camel(&name.to_string()), name.span()),
                            getter_name: format_ident!("lent_{}", name),
                            getter: getter(&field.attrs, &name)?,
                            member: name,
                            ty: field.ty.clone(),
                        })
                    })
                    .collect::<Result<_>>()?;
                (Kind::Product, children)
            }
            Data::Enum(data) => {
                let children = data
                    .variants
                    .iter()
                    .map(|variant| {
                        let name = &variant.ident;
                        let Fields::Unnamed(fields) = &variant.fields else {
                            return Err(Error::new_spanned(
                                name,
                                "each variant holds one part: `Variant(Part)`",
                            ));
                        };
                        let [field] = Vec::from_iter(&fields.unnamed)[..] else {
                            return Err(Error::new_spanned(
                                fields,
                                "each variant holds one part: `Variant(Part)`",
                            ));
                        };
                        Ok(Child {
                            member: name.clone(),
                            tag: name.clone(),
                            getter_name: format_ident!("lent_{}", snake(&name.to_string())),
                            ty: field.ty.clone(),
                            getter: getter(&variant.attrs, name)?,
                        })
                    })
                    .collect::<Result<_>>()?;
                (Kind::Sum, children)
            }
            Data::Union(_) => {
                return refused("#[derive(Part)] takes a struct with named fields, or an enum");
            }
        };
        Ok(Self {
            name: input.ident.clone(),
            vis: input.vis.clone(),
            generics: input.generics.clone(),
            clock,
            lent,
            derives,
            kind,
            children,
        })
    }

    fn named(&self, what: &str) -> Ident {
        format_ident!("{}{}", self.name, what)
    }

    /// The shape that holds one child's value: `XField` for a struct, `XVariant` for an enum.
    fn one(&self) -> Ident {
        match self.kind {
            Kind::Product => self.named("Field"),
            Kind::Sum => self.named("Variant"),
        }
    }

    /// The shape of the reading: every field's for a struct, the variant's for an enum.
    fn read_shape(&self) -> Ident {
        match self.kind {
            Kind::Product => self.named("Fields"),
            Kind::Sum => self.one(),
        }
    }

    fn bare_params(&self) -> Vec<Tokens> {
        params(&self.generics, true)
    }

    /// `alias` as the shape `shape` at each child's associated type `<Child as #traited>::#assoc`.
    fn alias(
        &self,
        alias: &Ident,
        doc: &str,
        shape: &Ident,
        traited: &Tokens,
        assoc: &str,
    ) -> Tokens {
        let tys: Vec<&Type> = self.children.iter().map(|child| &child.ty).collect();
        alias_of(
            &self.vis,
            &self.generics,
            alias,
            doc,
            shape,
            &tys,
            traited,
            assoc,
            false,
        )
    }

    fn part(&self) -> Tokens {
        let shapes = self.shapes();
        let getters = self.getters();
        let circuit = self.circuit();
        quote! {
            #shapes
            #getters
            #circuit
        }
    }

    /// A struct's record of its fields' views, or an enum's `View`, each child's view mapped by its tag.
    fn views(&self) -> Tokens {
        let Self {
            name,
            vis,
            generics,
            lent,
            kind,
            children,
            ..
        } = self;
        let (one, ev) = (self.one(), self.named("Ev"));
        let (implied, of, _) = generics.split_for_impl();
        let mut generics = generics.clone();
        generics
            .make_where_clause()
            .predicates
            .push(syn::parse_quote!(#ev #of: 'static));
        let whered = &generics.where_clause;
        let tags: Vec<&Ident> = children.iter().map(|c| &c.tag).collect();
        let getters: Vec<&Ident> = children.iter().map(|c| &c.getter_name).collect();
        match kind {
            Kind::Product => {
                let (views, each) = (self.named("Views"), self.read_shape());
                let members: Vec<&Ident> = children.iter().map(|c| &c.member).collect();
                let params = self.bare_params();
                let nodes = children.iter().map(|_| quote!(::viewtree::Node<#ev #of>));
                let doc = format!(
                    "The views of [`{name}`]'s fields, each mapped into [`{name}`]'s events by its field's variant."
                );
                quote! {
                    #[doc = #doc]
                    #vis type #views<#(#params),*> = #each<#(#nodes),*>;

                    impl #implied #name #of #whered {
                        /// Each field's view, lent its part of `lent`, for the owner to place.
                        #vis fn views(&self, lent: &#lent) -> #views #of {
                            #each {
                                #(#members: ::viewtree::Node::map(
                                    ::viewtree::View::view(&self.#members, Self::#getters(lent)),
                                    #one::#tags,
                                ),)*
                            }
                        }
                    }
                }
            }
            Kind::Sum => quote! {
                #[automatically_derived]
                impl #implied ::viewtree::View for #name #of #whered {
                    fn view(
                        &self,
                        lent: <Self as ::clocked::Part>::Lent<'_>,
                    ) -> ::viewtree::Node<<Self as ::clocked::Part>::Ev> {
                        match *self {
                            #(#name::#tags(ref part) => ::viewtree::Node::map(
                                ::viewtree::View::view(part, Self::#getters(lent)),
                                #one::#tags,
                            ),)*
                        }
                    }
                }
            },
        }
    }

    /// The shapes, with the derives asked for, and the aliases that name them at the children's types.
    fn shapes(&self) -> Tokens {
        let Self {
            name,
            vis,
            derives,
            kind,
            children,
            ..
        } = self;
        let derives = (!derives.is_empty()).then(|| quote!(#[derive(#(#derives),*)]));
        let tags: Vec<&Ident> = children.iter().map(|c| &c.tag).collect();
        let (one, read_shape) = (self.one(), self.read_shape());
        let (child, each) = match kind {
            Kind::Product => ("field", "each field's reading"),
            Kind::Sum => ("variant", "the reading of the variant it is in"),
        };
        let one_doc =
            format!("One of [`{name}`]'s {child}s, holding a value of that {child}'s type.");
        let each_shape = match kind {
            Kind::Product => {
                let members = children.iter().map(|c| &c.member);
                let doc =
                    format!("Each of [`{name}`]'s fields, holding a value of that field's type.");
                quote! {
                    #[doc = #doc]
                    #derives
                    #vis struct #read_shape<#(#tags),*> {
                        #(#vis #members: #tags,)*
                    }
                }
            }
            Kind::Sum => quote!(),
        };
        let aliases = [
            self.alias(
                &self.named("Ev"),
                &format!("The events of [`{name}`], each tagged with the {child} it is for."),
                &one,
                &quote!(::clocked::Part),
                "Ev",
            ),
            self.alias(
                &self.named("Out"),
                &format!("The outputs of [`{name}`], each tagged with the {child} that answered."),
                &one,
                &quote!(::clocked::Circuit),
                "Out",
            ),
            self.alias(
                &self.named("Reading"),
                &format!("The reading of [`{name}`]: {each}."),
                &read_shape,
                &quote!(::clocked::Readout),
                "Reading",
            ),
        ];
        quote! {
            #[doc = #one_doc]
            #derives
            #vis enum #one<#(#tags),*> {
                #(#tags(#tags),)*
            }

            #each_shape

            #(#aliases)*
        }
    }

    /// Each child's getter, from the closure written on it.
    fn getters(&self) -> Tokens {
        let Self {
            name,
            vis,
            generics,
            lent,
            children,
            ..
        } = self;
        let (implied, of, whered) = generics.split_for_impl();
        let getters = children.iter().map(|child| {
            let (ty, getter) = (&child.ty, &child.getter_name);
            let input = &child.getter.inputs[0];
            let body = &child.getter.body;
            let doc = format!("The part of the store that `{}` is lent.", child.member);
            quote! {
                #[doc = #doc]
                #vis fn #getter<'lent>(lent: &'lent #lent) -> <#ty as ::clocked::Part>::Lent<'lent> {
                    let #input = lent;
                    #body
                }
            }
        });
        quote! {
            impl #implied #name #of #whered {
                #(#getters)*
            }
        }
    }

    /// What a routed product or a sum says it holds: each child's name and wiring, of a sum the variant in use.
    fn held(&self) -> Tokens {
        let Self {
            name,
            kind,
            children,
            ..
        } = self;
        let members: Vec<&Ident> = children.iter().map(|c| &c.member).collect();
        let tags: Vec<&Ident> = children.iter().map(|c| &c.tag).collect();
        let called = members.iter().map(ToString::to_string);
        match kind {
            Kind::Product => quote! {
                [#((
                    ::std::string::String::from(#called),
                    ::clocked::Circuit::wiring(&self.#members),
                )),*]
            },
            Kind::Sum => quote! {
                [match *self {
                    #(#name::#tags(ref part) => (
                        ::std::string::String::from(#called),
                        ::clocked::Circuit::wiring(part),
                    ),)*
                }]
            },
        }
    }

    /// `Circuit`, `Readout`, `Reset` and `Part`: an event steps the child it names, lent its part of the store.
    fn circuit(&self) -> Tokens {
        let Self {
            name,
            generics,
            clock,
            lent,
            kind,
            children,
            ..
        } = self;
        let (one, read_shape) = (self.one(), self.read_shape());
        let (ev, out, reading) = (self.named("Ev"), self.named("Out"), self.named("Reading"));
        let (implied, of, whered) = generics.split_for_impl();
        let members: Vec<&Ident> = children.iter().map(|c| &c.member).collect();
        let tags: Vec<&Ident> = children.iter().map(|c| &c.tag).collect();
        let getters: Vec<&Ident> = children.iter().map(|c| &c.getter_name).collect();
        let held = self.held();
        let (answer, step, read, reset) = match kind {
            Kind::Product => (
                quote!(#out #of),
                quote! {
                    match event {
                        #(#one::#tags(event) => #one::#tags(::clocked::Circuit::step(
                            &mut self.#members,
                            tick,
                            (Self::#getters(lent), event),
                        )),)*
                    }
                },
                quote!(#read_shape { #(#members: ::clocked::Readout::reading(&self.#members),)* }),
                quote!(#(::clocked::Reset::reset(&mut self.#members);)*),
            ),
            Kind::Sum => {
                let arms = children.iter().map(|child| {
                    let (tag, getter) = (&child.tag, &child.getter_name);
                    let others = tags.iter().filter(|other| **other != tag);
                    quote! {
                        #name::#tag(ref mut part) => match event {
                            #one::#tag(event) => ::core::result::Result::Ok(#one::#tag(
                                ::clocked::Circuit::step(part, tick, (Self::#getter(lent), event)),
                            )),
                            #(#one::#others(_) => ::core::result::Result::Err(::clocked::Gone),)*
                        }
                    }
                });
                (
                    quote!(::core::result::Result<#out #of, ::clocked::Gone>),
                    quote!(match *self { #(#arms,)* }),
                    quote!(match *self { #(#name::#tags(ref part) => #one::#tags(::clocked::Readout::reading(part)),)* }),
                    quote!(match *self { #(#name::#tags(ref mut part) => ::clocked::Reset::reset(part),)* }),
                )
            }
        };
        quote! {
            #[automatically_derived]
            impl #implied ::clocked::Circuit for #name #of #whered {
                type Clock = #clock;
                type In<'lent> = (&'lent #lent, #ev #of);
                type Out = #answer;
                fn step(
                    &mut self,
                    tick: ::clocked::Tick<Self::Clock>,
                    (lent, event): Self::In<'_>,
                ) -> Self::Out {
                    #step
                }

                fn wiring(&self) -> ::clocked::Wiring {
                    ::clocked::Wiring::routed::<Self>(#held)
                }
            }

            #[automatically_derived]
            impl #implied ::clocked::Readout for #name #of #whered {
                type Reading = #reading #of;
                fn reading(&self) -> Self::Reading {
                    #read
                }
            }

            #[automatically_derived]
            impl #implied ::clocked::Reset for #name #of #whered {
                fn reset(&mut self) {
                    #reset
                }
            }

            #[automatically_derived]
            impl #implied ::clocked::Part for #name #of #whered {
                type Lent<'lent> = &'lent #lent;
                type Ev = #ev #of;
            }
        }
    }
}

/// The type's own parameters without their bounds or defaults, as an alias declares them (`const N: usize`) or as a
/// use names them (`N`).
fn params(generics: &Generics, declared: bool) -> Vec<Tokens> {
    generics
        .params
        .iter()
        .map(|param| match param {
            GenericParam::Lifetime(l) => {
                let l = &l.lifetime;
                quote!(#l)
            }
            GenericParam::Type(t) => {
                let t = &t.ident;
                quote!(#t)
            }
            GenericParam::Const(c) => {
                let (name, ty) = (&c.ident, &c.ty);
                if declared {
                    quote!(const #name: #ty)
                } else {
                    quote!(#name)
                }
            }
        })
        .collect()
}

/// `alias` as the shape `shape` at each type's associated type `<Type as #traited>::#assoc`. With `tick`, the alias
/// takes a lifetime `'tick` first, which the associated type is taken at.
#[allow(clippy::too_many_arguments)]
fn alias_of(
    vis: &Visibility,
    generics: &Generics,
    alias: &Ident,
    doc: &str,
    shape: &Ident,
    tys: &[&Type],
    traited: &Tokens,
    assoc: &str,
    tick: bool,
) -> Tokens {
    let params = params(generics, true);
    let assoc = format_ident!("{assoc}");
    let at = tick.then(|| quote!(<'tick>));
    let tick_param = tick.then(|| quote!('tick,));
    let projected = tys.iter().map(|ty| quote!(<#ty as #traited>::#assoc #at));
    quote! {
        #[doc = #doc]
        #vis type #alias<#tick_param #(#params),*> = #shape<#(#projected),*>;
    }
}

impl Every {
    fn parse(input: &DeriveInput, container: Container) -> Result<Self> {
        let Container {
            clock,
            lent,
            derives,
            ..
        } = container;
        if lent.is_some() {
            return Err(Error::new_spanned(
                &input.ident,
                "`lent` has no meaning with `every_tick`: no store is lent, each field takes its own input",
            ));
        }
        let Data::Struct(data) = &input.data else {
            return Err(Error::new_spanned(
                &input.ident,
                "`every_tick` takes a struct with named fields",
            ));
        };
        let Fields::Named(fields) = &data.fields else {
            return Err(Error::new_spanned(
                &input.ident,
                "`every_tick` takes a struct with named fields: each field's name names its input",
            ));
        };
        let fields = fields
            .named
            .iter()
            .map(|field| {
                let name = field.ident.clone().expect("a named field has a name");
                let tag = Ident::new(&camel(&name.to_string()), name.span());
                Ok((name, tag, field.ty.clone()))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            name: input.ident.clone(),
            vis: input.vis.clone(),
            generics: input.generics.clone(),
            clock: clock.ok_or_else(|| missing(input, "clock"))?,
            derives,
            fields,
        })
    }

    /// The record of the fields' values, aliases that name it at their inputs, outputs and readings, and the
    /// circuit that steps each field once a tick.
    fn part(&self) -> Tokens {
        let Self {
            name,
            vis,
            generics,
            clock,
            derives,
            fields,
        } = self;
        let record = format_ident!("{name}Fields");
        let (input, out, reading) = (
            format_ident!("{name}In"),
            format_ident!("{name}Out"),
            format_ident!("{name}Reading"),
        );
        let members: Vec<&Ident> = fields.iter().map(|(member, ..)| member).collect();
        let tags: Vec<&Ident> = fields.iter().map(|(_, tag, _)| tag).collect();
        let tys: Vec<&Type> = fields.iter().map(|(.., ty)| ty).collect();
        let derives = (!derives.is_empty()).then(|| quote!(#[derive(#(#derives),*)]));
        let record_doc =
            format!("Each of [`{name}`]'s fields, holding a value of that field's type.");
        let circuit = quote!(::clocked::Circuit);
        let aliases = [
            alias_of(
                vis,
                generics,
                &input,
                &format!("The input of [`{name}`]: each field's input."),
                &record,
                &tys,
                &circuit,
                "In",
                true,
            ),
            alias_of(
                vis,
                generics,
                &out,
                &format!("The output of [`{name}`]: each field's output."),
                &record,
                &tys,
                &circuit,
                "Out",
                false,
            ),
            alias_of(
                vis,
                generics,
                &reading,
                &format!("The reading of [`{name}`]: each field's reading."),
                &record,
                &tys,
                &quote!(::clocked::Readout),
                "Reading",
                false,
            ),
        ];
        let (implied, of, whered) = generics.split_for_impl();
        let tick_of = {
            let used = params(generics, false);
            quote!(<'tick, #(#used),*>)
        };
        let wiring = beside_wiring(&members);
        quote! {
            #[doc = #record_doc]
            #derives
            #vis struct #record<#(#tags),*> {
                #(#vis #members: #tags,)*
            }

            #(#aliases)*

            #[automatically_derived]
            impl #implied ::clocked::Circuit for #name #of #whered {
                type Clock = #clock;
                type In<'tick> = #input #tick_of;
                type Out = #out #of;
                fn step(
                    &mut self,
                    tick: ::clocked::Tick<Self::Clock>,
                    input: Self::In<'_>,
                ) -> Self::Out {
                    #record {
                        #(#members: ::clocked::Circuit::step(&mut self.#members, tick, input.#members),)*
                    }
                }

                #wiring
            }

            #[automatically_derived]
            impl #implied ::clocked::Readout for #name #of #whered {
                type Reading = #reading #of;
                fn reading(&self) -> Self::Reading {
                    #record { #(#members: ::clocked::Readout::reading(&self.#members),)* }
                }
            }

            #[automatically_derived]
            impl #implied ::clocked::Reset for #name #of #whered {
                fn reset(&mut self) {
                    #(::clocked::Reset::reset(&mut self.#members);)*
                }
            }
        }
    }
}

/// The container's `#[part(clock = .., lent = .., derive(..), every_tick, input(..), out = ..)]`.
struct Container {
    clock: Option<Type>,
    lent: Option<Type>,
    derives: Vec<Path>,
    form: Form,
    inputs: Vec<(Ident, Type)>,
    out: Option<ExprClosure>,
}

/// How a struct is stepped: by the events that name a field, or every field each tick.
enum Form {
    Routed,
    EveryTick,
}

/// The wiring of a record of fields: each hears its own input, and the answer is all of them.
fn beside_wiring(members: &[&Ident]) -> Tokens {
    let called = members.iter().map(ToString::to_string);
    let (places, answered) = (0..members.len(), 0..members.len());
    quote! {
        fn wiring(&self) -> ::clocked::Wiring {
            ::clocked::Wiring::parts::<Self>(
                &[],
                ::std::vec![#(::clocked::wiring::Placed {
                    name: ::std::string::String::from(#called),
                    hears: ::clocked::wiring::Hears::One(::std::vec![
                        ::clocked::wiring::Wire::InputAt(#places),
                    ]),
                    wiring: ::clocked::Circuit::wiring(&self.#members),
                }),*],
                ::std::vec![#(::clocked::wiring::Wire::Part(#answered)),*],
            )
        }
    }
}

fn container(input: &DeriveInput) -> Result<Container> {
    let mut found = Container {
        clock: None,
        lent: None,
        derives: Vec::new(),
        form: Form::Routed,
        inputs: Vec::new(),
        out: None,
    };
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("part")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("clock") {
                found.clock = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("lent") {
                found.lent = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("every_tick") {
                found.form = Form::EveryTick;
            } else if meta.path.is_ident("input") {
                let content;
                syn::parenthesized!(content in meta.input);
                let named = |content: syn::parse::ParseStream| {
                    let name: Ident = content.parse()?;
                    content.parse::<Token![:]>()?;
                    Ok((name, content.parse::<Type>()?))
                };
                found
                    .inputs
                    .extend(Punctuated::<_, Token![,]>::parse_terminated_with(&content, named)?);
            } else if meta.path.is_ident("out") {
                found.out = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("derive") {
                let content;
                syn::parenthesized!(content in meta.input);
                found
                    .derives
                    .extend(Punctuated::<Path, Token![,]>::parse_terminated(&content)?);
            } else {
                return Err(meta.error(
                    "expected `clock = ..`, `lent = ..`, `derive(..)`, `every_tick`, `input(..)` or `out = ..`",
                ));
            }
            Ok(())
        })?;
    }
    Ok(found)
}

fn missing(input: &DeriveInput, what: &str) -> Error {
    Error::new_spanned(
        &input.ident,
        format!("#[derive(Part)] needs `#[part({what} = ..)]` on the type"),
    )
}

/// A child's `#[part(lent = |l: &Lent| ..)]`: a closure of one argument, the owner's lent store.
fn getter(attrs: &[Attribute], name: &Ident) -> Result<ExprClosure> {
    let mut getter: Option<ExprClosure> = None;
    for attr in attrs.iter().filter(|a| a.path().is_ident("part")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("lent") {
                getter = Some(meta.value()?.parse()?);
                Ok(())
            } else {
                Err(meta.error("expected `lent = |l: &Lent| ..`"))
            }
        })?;
    }
    let getter = getter.ok_or_else(|| {
        Error::new(
            name.span(),
            format!(
                "`{name}` needs `#[part(lent = |l: &Lent| ..)]`: the part of the store it is lent"
            ),
        )
    })?;
    if getter.inputs.len() == 1 {
        Ok(getter)
    } else {
        Err(Error::new_spanned(
            &getter.inputs,
            "a getter takes one argument, the owner's lent store",
        ))
    }
}

/// `snake_case` as `UpperCamelCase`.
fn camel(snake: &str) -> String {
    snake
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// `UpperCamelCase` as `snake_case`.
fn snake(camel: &str) -> String {
    camel
        .chars()
        .enumerate()
        .flat_map(|(at, letter)| {
            let gap = (at > 0 && letter.is_uppercase()).then_some('_');
            gap.into_iter().chain(letter.to_lowercase())
        })
        .collect()
}
