//! `#[derive(Part)]` makes one part of a struct of parts, or of an enum of parts.
//!
//! **A struct** is the routed product of its fields. An event names the one field it is for, so the input is a sum of
//! the fields' events, the output a sum of their outputs, and the reading the record of their readings. Each field is
//! lent its own part of the store through a getter written on it.
//!
//! ```ignore
//! #[derive(Part)]
//! #[part(clock = Event, lent = AddLent, derive(Debug, Clone, PartialEq))]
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
//! getters `AddSheet::lent_body` and `AddSheet::lent_group`, and `Machine`, `Readout`, `Reset` and `Part` for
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
//! In a type with generics, build and match through the shapes (`AddSheetField::Body`), since a projection in an alias
//! cannot be inferred back.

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
    Composite::parse(&input)
        .map_or_else(Error::into_compile_error, |composite| composite.part())
        .into()
}

/// The views of a struct or enum of parts: see the crate's documentation.
#[proc_macro_derive(Views, attributes(part))]
pub fn derive_views(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    Composite::parse(&input)
        .map_or_else(Error::into_compile_error, |composite| composite.views())
        .into()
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
    fn parse(input: &DeriveInput) -> Result<Self> {
        let (clock, lent, derives) = container(input)?;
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
            Data::Enum(data) if data.variants.is_empty() => {
                return refused(
                    "#[derive(Part)] takes an enum with a variant: a sum is in one of them",
                );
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

    /// The type's own parameters, without their bounds or defaults, as an alias declares them.
    fn bare_params(&self) -> Vec<Tokens> {
        self.generics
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
                    quote!(const #name: #ty)
                }
            })
            .collect()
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
        let vis = &self.vis;
        let params = self.bare_params();
        let assoc = format_ident!("{assoc}");
        let projected = self.children.iter().map(|child| {
            let ty = &child.ty;
            quote!(<#ty as #traited>::#assoc)
        });
        quote! {
            #[doc = #doc]
            #vis type #alias<#(#params),*> = #shape<#(#projected),*>;
        }
    }

    fn part(&self) -> Tokens {
        let shapes = self.shapes();
        let getters = self.getters();
        let machine = self.machine();
        quote! {
            #shapes
            #getters
            #machine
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
                        match self {
                            #(#name::#tags(part) => ::viewtree::Node::map(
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
                &quote!(::clocked::Machine),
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

    /// `Machine`, `Readout`, `Reset` and `Part`: an event steps the child it names, lent its part of the store.
    fn machine(&self) -> Tokens {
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
        let (answer, step, read, reset) = match kind {
            Kind::Product => (
                quote!(#out #of),
                quote! {
                    match event {
                        #(#one::#tags(event) => #one::#tags(::clocked::Machine::step(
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
                        #name::#tag(part) => match event {
                            #one::#tag(event) => ::core::result::Result::Ok(#one::#tag(
                                ::clocked::Machine::step(part, tick, (Self::#getter(lent), event)),
                            )),
                            #(#one::#others(_) => ::core::result::Result::Err(::clocked::Gone),)*
                        }
                    }
                });
                (
                    quote!(::core::result::Result<#out #of, ::clocked::Gone>),
                    quote!(match self { #(#arms,)* }),
                    quote!(match self { #(#name::#tags(part) => #one::#tags(::clocked::Readout::reading(part)),)* }),
                    quote!(match self { #(#name::#tags(part) => ::clocked::Reset::reset(part),)* }),
                )
            }
        };
        quote! {
            #[automatically_derived]
            impl #implied ::clocked::Machine for #name #of #whered {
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

/// The container's `#[part(clock = .., lent = .., derive(..))]`.
fn container(input: &DeriveInput) -> Result<(Type, Type, Vec<Path>)> {
    let (mut clock, mut lent, mut derives) = (None, None, Vec::new());
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("part")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("clock") {
                clock = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("lent") {
                lent = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("derive") {
                let content;
                syn::parenthesized!(content in meta.input);
                derives.extend(Punctuated::<Path, Token![,]>::parse_terminated(&content)?);
            } else {
                return Err(meta.error("expected `clock = ..`, `lent = ..` or `derive(..)`"));
            }
            Ok(())
        })?;
    }
    let missing = |what: &str| {
        Error::new_spanned(
            &input.ident,
            format!("#[derive(Part)] needs `#[part({what} = ..)]` on the type"),
        )
    };
    Ok((
        clock.ok_or_else(|| missing("clock"))?,
        lent.ok_or_else(|| missing("lent"))?,
        derives,
    ))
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
