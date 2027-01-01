//! `#[derive(Applications)]`, which `tileshost` exports, on an enum with the page type of one application in each case.
//!
//! ```ignore
//! #[derive(Clone, PartialEq, Eq, Applications)]
//! #[applications(derive(Serialize, Deserialize))]
//! enum Screen { Todos(todos::Page), Mail(mail::Page) }
//! ```
//!
//! writes `tiles::Page`, `Home`, `Address` and `tileshost::Dressed` for `Screen`, each by cases, and `From` for each
//! case. `ScreenKind` is the sum of the applications' kinds, and `#[applications(derive(..))]`, which may be left out,
//! puts derives on it: a desktop that is kept needs `Serialize` and `Deserialize`. `ScreenLeaf` is the sum of their
//! leaves, written as `{ "type": "Mail", "leaf": .. }`.
//!
//! Each case's page type is a `tiles::Application`. The enum does not compile where two of their names are one, or one
//! begins the other.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote, quote_spanned};
use syn::ext::IdentExt as _;
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Error, Fields, Ident, Path, Result, Token, Type, Variant};

/// The README of `tiles` shows this derive, and this crate's tests have what its example needs.
#[cfg(doctest)]
#[doc = include_str!("../../tiles/README.md")]
struct Readme;

#[proc_macro_derive(Applications, attributes(applications))]
pub fn applications(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// One application: the case, and the type of its pages.
struct Case<'a> {
    name: &'a Ident,
    page: &'a Type,
}

fn case(variant: &Variant) -> Result<Case<'_>> {
    match &variant.fields {
        Fields::Unnamed(fields) if fields.unnamed.len() == 1 => Ok(Case {
            name: &variant.ident,
            page: &fields.unnamed[0].ty,
        }),
        Fields::Unnamed(_) | Fields::Named(_) | Fields::Unit => Err(Error::new_spanned(
            variant,
            format!(
                "a case of Applications holds the page type of one application: `{}(its::Page)`",
                variant.ident
            ),
        )),
    }
}

/// The applications of the enum. Every case that is none is an error of its own.
fn cases(input: &DeriveInput) -> Result<Vec<Case<'_>>> {
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            "Applications is for an enum with one application in each case",
        ));
    };
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "Applications is for an enum that names its applications, so it takes no parameter",
        ));
    }
    if data.variants.is_empty() {
        return Err(Error::new_spanned(
            &input.ident,
            "Applications needs a case for each application, and this enum has none",
        ));
    }
    let mut cases = Vec::new();
    let mut wrong: Option<Error> = None;
    for variant in &data.variants {
        match (case(variant), &mut wrong) {
            (Ok(case), _) => cases.push(case),
            (Err(error), Some(all)) => all.combine(error),
            (Err(error), None) => wrong = Some(error),
        }
    }
    wrong.map_or(Ok(cases), Err)
}

/// What `#[applications(derive(..))]` puts on the sum of the kinds.
fn on_kind(input: &DeriveInput) -> Result<Vec<Path>> {
    let mut derives = Vec::new();
    for attr in &input.attrs {
        if !attr.path().is_ident("applications") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if !meta.path.is_ident("derive") {
                return Err(meta.error("derive(..), for the sum of the kinds"));
            }
            let paths;
            syn::parenthesized!(paths in meta.input);
            derives.extend(Punctuated::<Path, Token![,]>::parse_terminated(&paths)?);
            Ok(())
        })?;
    }
    Ok(derives)
}

/// The applications' names are constants of other crates, which only the compiler reads: one assertion for each name, and
/// one for each two.
fn names(cases: &[Case]) -> Tokens {
    let each = cases.iter().enumerate().map(|(k, Case { name, page })| {
        let no_name = format!(
            "the name of the application in `{name}` is not one or more ASCII letters, digits and `-`"
        );
        let earlier = cases[..k].iter().map(|other| {
            let (first, its) = (other.name, other.page);
            let clash = format!(
                "the applications in `{first}` and `{name}` have one name, or the name of one begins the other's, so an address would not say whose page it is"
            );
            quote_spanned! {name.span()=>
                const _: () = ::core::assert!(
                    ::tiles::derived::apart(<#its as ::tiles::Application>::NAME, <#page as ::tiles::Application>::NAME),
                    #clash
                );
            }
        });
        quote_spanned! {name.span()=>
            const _: () = ::core::assert!(::tiles::derived::is_name(<#page as ::tiles::Application>::NAME), #no_name);
            #(#earlier)*
        }
    });
    quote!(#(#each)*)
}

fn expand(input: &DeriveInput) -> Result<Tokens> {
    let all = cases(input)?;
    let derives = on_kind(input)?;
    let (screen, vis) = (&input.ident, &input.vis);
    let (kind, leaf) = (format_ident!("{screen}Kind"), format_ident!("{screen}Leaf"));
    let case: Vec<&Ident> = all.iter().map(|c| c.name).collect();
    let tag: Vec<String> = case.iter().map(|name| name.unraw().to_string()).collect();
    let page: Vec<&Type> = all.iter().map(|c| c.page).collect();
    let names = names(&all);
    Ok(quote! {
        #names

        #[allow(missing_docs)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, #(#derives),*)]
        #vis enum #kind { #(#case(<#page as ::tiles::Page>::Kind),)* }

        #[allow(missing_docs)]
        #[derive(Clone, ::tileshost::derived::ts_rs::TS)]
        #[ts(crate = "::tileshost::derived::ts_rs", tag = "type")]
        #vis enum #leaf { #(#case { #[ts(inline)] leaf: <#page as ::tileshost::Dressed>::Leaf },)* }

        // Serde's derive would need `serde(crate = ..)`, at which the derive of `TS` warns.
        #[automatically_derived]
        impl ::tileshost::derived::serde::Serialize for #leaf {
            fn serialize<S: ::tileshost::derived::serde::Serializer>(
                &self,
                to: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                use ::tileshost::derived::serde::ser::SerializeStruct as _;
                let mut object = to.serialize_struct(::core::stringify!(#leaf), 2)?;
                match self {
                    #(Self::#case { leaf } => {
                        object.serialize_field("type", #tag)?;
                        object.serialize_field("leaf", leaf)?;
                    })*
                }
                object.end()
            }
        }

        #[automatically_derived]
        impl ::tiles::Page for #screen {
            type Kind = #kind;
            fn kind(&self) -> #kind {
                match self { #(Self::#case(page) => #kind::#case(<#page as ::tiles::Page>::kind(page)),)* }
            }
            fn shape(&self) -> ::tiles::Shape {
                match self { #(Self::#case(page) => <#page as ::tiles::Page>::shape(page),)* }
            }
            fn share(&self) -> ::tiles::Share {
                match self { #(Self::#case(page) => <#page as ::tiles::Page>::share(page),)* }
            }
            fn text(&self) -> Self {
                match self { #(Self::#case(page) => Self::#case(<#page as ::tiles::Page>::text(page)),)* }
            }
        }

        #[automatically_derived]
        impl ::tiles::Home for #screen {
            fn home(&self) -> Self {
                match self { #(Self::#case(page) => Self::#case(<#page as ::tiles::Home>::home(page)),)* }
            }
        }

        #[automatically_derived]
        impl ::tiles::Address for #screen {
            fn print(&self) -> ::std::string::String {
                match self { #(Self::#case(page) => ::tiles::named::<#page>(page),)* }
            }
            fn parse(address: &str) -> ::core::option::Option<Self> {
                ::core::option::Option::None
                    #(.or_else(|| ::tiles::derived::unnamed::<#page>(address).map(Self::#case)))*
            }
            fn follow(&self, link: &str) -> ::core::option::Option<Self> {
                match self { #(Self::#case(page) => <#page as ::tiles::Address>::follow(page, link).map(Self::#case),)* }
            }
        }

        #[automatically_derived]
        impl ::tileshost::Dressed for #screen {
            type Leaf = #leaf;
            fn leaf(&self) -> #leaf {
                match self { #(Self::#case(page) => #leaf::#case { leaf: <#page as ::tileshost::Dressed>::leaf(page) },)* }
            }
        }

        #(
            #[automatically_derived]
            impl ::core::convert::From<#page> for #screen {
                fn from(page: #page) -> Self {
                    Self::#case(page)
                }
            }
        )*
    })
}
