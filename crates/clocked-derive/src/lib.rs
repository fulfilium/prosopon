//! `#[derive(Part)]`: a struct whose fields are parts is one part, the routed product of its fields. An event names
//! the one field it is for, so the input is a sum of the fields' events, the output a sum of their outputs, and the
//! reading the record of their readings. Each field is lent its own part of the store through a getter written on it.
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
//! `AddSheet`, whose lent store is `&AddLent`. In a struct with generics, build and match through the shapes
//! (`AddSheetField::Body`), since a projection in an alias cannot be inferred back.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Data, DeriveInput, Error, ExprClosure, Fields, GenericParam, Generics, Ident, Path, Result,
    Token, Type, Visibility,
};

/// The part a struct of parts makes: see the crate's documentation.
#[proc_macro_derive(Part, attributes(part))]
pub fn derive_part(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    Composite::parse(&input)
        .map_or_else(Error::into_compile_error, |composite| composite.part())
        .into()
}

/// A struct of parts, read from its declaration: the names it gives, its clock and lent store, and its fields.
struct Composite {
    name: Ident,
    vis: Visibility,
    generics: Generics,
    clock: Type,
    lent: Type,
    derives: Vec<Path>,
    children: Vec<Child>,
}

/// One field: its name, the variant that tags its events and outputs, its type, and its getter.
struct Child {
    field: Ident,
    tag: Ident,
    getter_name: Ident,
    ty: Type,
    getter: ExprClosure,
}

impl Composite {
    fn parse(input: &DeriveInput) -> Result<Self> {
        let (clock, lent, derives) = container(input)?;
        let Data::Struct(data) = &input.data else {
            return Err(Error::new_spanned(
                &input.ident,
                "#[derive(Part)] takes a struct with named fields",
            ));
        };
        let Fields::Named(fields) = &data.fields else {
            return Err(Error::new_spanned(
                &input.ident,
                "#[derive(Part)] takes a struct with named fields: each field's name names its events",
            ));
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
                    field: name,
                    ty: field.ty.clone(),
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            name: input.ident.clone(),
            vis: input.vis.clone(),
            generics: input.generics.clone(),
            clock,
            lent,
            derives,
            children,
        })
    }

    fn named(&self, what: &str) -> Ident {
        format_ident!("{}{}", self.name, what)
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

    /// `alias` as the shape `shape` at each field's associated type `<Field as #traited>::#assoc`.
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

    /// The two shapes, with the derives asked for, and the aliases that name them at the fields' types.
    fn shapes(&self) -> Tokens {
        let Self {
            name,
            vis,
            derives,
            children,
            ..
        } = self;
        let (one, each) = (self.named("Field"), self.named("Fields"));
        let derives = (!derives.is_empty()).then(|| quote!(#[derive(#(#derives),*)]));
        let members = children.iter().map(|c| &c.field);
        let tags: Vec<&Ident> = children.iter().map(|c| &c.tag).collect();
        let one_doc = format!("One of [`{name}`]'s fields, holding a value of that field's type.");
        let each_doc =
            format!("Each of [`{name}`]'s fields, holding a value of that field's type.");
        let aliases = [
            self.alias(
                &self.named("Ev"),
                &format!("The events of [`{name}`], each tagged with the one field it is for."),
                &one,
                &quote!(::clocked::Part),
                "Ev",
            ),
            self.alias(
                &self.named("Out"),
                &format!("The outputs of [`{name}`], each tagged with the field that answered."),
                &one,
                &quote!(::clocked::Machine),
                "Out",
            ),
            self.alias(
                &self.named("Reading"),
                &format!("The reading of [`{name}`]: each field's reading."),
                &each,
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

            #[doc = #each_doc]
            #derives
            #vis struct #each<#(#tags),*> {
                #(#vis #members: #tags,)*
            }

            #(#aliases)*
        }
    }

    /// Each field's getter, from the closure written on it.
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
            let doc = format!("The part of the store that `{}` is lent.", child.field);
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

    /// `Machine`, `Readout`, `Reset` and `Part`: an event steps the field it names, lent its part of the store.
    fn machine(&self) -> Tokens {
        let Self {
            name,
            generics,
            clock,
            lent,
            children,
            ..
        } = self;
        let (one, each) = (self.named("Field"), self.named("Fields"));
        let (ev, out, reading) = (self.named("Ev"), self.named("Out"), self.named("Reading"));
        let (implied, of, whered) = generics.split_for_impl();
        let members: Vec<&Ident> = children.iter().map(|c| &c.field).collect();
        let tags = children.iter().map(|c| &c.tag);
        let getters = children.iter().map(|c| &c.getter_name);
        quote! {
            #[automatically_derived]
            impl #implied ::clocked::Machine for #name #of #whered {
                type Clock = #clock;
                type In<'lent> = (&'lent #lent, #ev #of);
                type Out = #out #of;
                fn step(
                    &mut self,
                    tick: ::clocked::Tick<Self::Clock>,
                    (lent, event): Self::In<'_>,
                ) -> Self::Out {
                    match event {
                        #(#one::#tags(event) => #one::#tags(::clocked::Machine::step(
                            &mut self.#members,
                            tick,
                            (Self::#getters(lent), event),
                        )),)*
                    }
                }
            }

            #[automatically_derived]
            impl #implied ::clocked::Readout for #name #of #whered {
                type Reading = #reading #of;
                fn reading(&self) -> Self::Reading {
                    #each { #(#members: ::clocked::Readout::reading(&self.#members),)* }
                }
            }

            #[automatically_derived]
            impl #implied ::clocked::Reset for #name #of #whered {
                fn reset(&mut self) {
                    #(::clocked::Reset::reset(&mut self.#members);)*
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

/// A field's `#[part(lent = |l: &Lent| ..)]`: a closure of one argument, the owner's lent store.
fn getter(attrs: &[syn::Attribute], name: &Ident) -> Result<ExprClosure> {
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
