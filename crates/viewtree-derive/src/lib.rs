//! `#[derive(Parts)]` on a struct with one field per part.
//!
//! ```ignore
//! #[derive(Parts)]
//! #[store(Shelf<Tasks>)]
//! struct State {
//!     #[place(shared = "tasks")] tasks: Tasks,
//!     #[place(shared = "tasks")] added: Added,
//!     #[place(view)] count: Set<u32>,
//! }
//! ```
//!
//! writes `StateKnown` (each field as `KnownPart<_>`), `StateEvent` (one variant per field, holding that part's
//! event), `StateReplica` (the store, and for each shared field who computes it), a marker `StateTasks` for each
//! field (a `Field`), a function `State::tasks(event) -> Update<State>` for each field, and `Parts for State`. At
//! least one field is shared, every shared field names the one store, and a part that has one writer cannot be shared.

use proc_macro::TokenStream;
use proc_macro2::{Ident, Span};
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr, parse_macro_input};

enum Where {
    View,
    Device,
    Shared(LitStr),
}

fn camel(name: &str) -> String {
    name.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

fn place(attrs: &[syn::Attribute], field: &Ident) -> syn::Result<Where> {
    let attr = attrs
        .iter()
        .find(|a| a.path().is_ident("place"))
        .ok_or_else(|| {
            syn::Error::new(
                field.span(),
                "a part needs #[place(view | device | shared = \"..\")]",
            )
        })?;
    let mut found = None;
    attr.parse_nested_meta(|m| {
        found = Some(if m.path.is_ident("view") {
            Where::View
        } else if m.path.is_ident("device") {
            Where::Device
        } else if m.path.is_ident("shared") {
            Where::Shared(m.value()?.parse()?)
        } else {
            return Err(m.error("view, device or shared = \"..\""));
        });
        Ok(())
    })?;
    found.ok_or_else(|| syn::Error::new(field.span(), "empty #[place]"))
}

/// The store the struct's `#[store(..)]` names.
fn store(input: &DeriveInput) -> syn::Result<syn::Type> {
    input
        .attrs
        .iter()
        .find(|a| a.path().is_ident("store"))
        .ok_or_else(|| {
            syn::Error::new(
                input.ident.span(),
                "Parts needs #[store(..)] naming the shared parts' store",
            )
        })?
        .parse_args()
}

#[proc_macro_derive(Parts, attributes(place, store))]
pub fn parts(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(input.ident.span(), "Parts is for a struct"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new(
            input.ident.span(),
            "Parts is for named fields",
        ));
    };
    let state = &input.ident;
    let vis = &input.vis;
    let known = Ident::new(&format!("{state}Known"), Span::call_site());
    let event = Ident::new(&format!("{state}Event"), Span::call_site());
    let replica = Ident::new(&format!("{state}Replica"), Span::call_site());
    let store_ty = store(input)?;
    let v = quote!(::viewtree::state);

    let Gathered {
        names,
        tys,
        variants,
        markers,
        places,
        sharing,
        shared,
    } = gather(state, fields, &v)?;
    let shared_names: Vec<_> = shared.iter().map(|(n, _)| n).collect();
    let shared_tys: Vec<_> = shared.iter().map(|(_, t)| t).collect();
    let one_writer = shared_tys.iter().map(|ty| quote_spanned_assert(ty, &v));
    let r = quote!(::viewtree::replica);

    Ok(quote! {
        #[derive(Debug, Clone, Default, PartialEq)]
        #vis struct #known { #(pub #names: #v::KnownPart<#tys>,)* }

        #[derive(Debug, Clone, PartialEq)]
        #vis enum #event { #(#variants(<#tys as #v::Part>::Event),)* }

        /// The store the shared parts are written to, and who computes each.
        #[derive(Clone)]
        #vis struct #replica {
            pub store: #store_ty,
            #(pub #shared_names: #r::Computes<#store_ty, #shared_tys>,)*
        }

        #(#one_writer)*

        impl #v::Parts for #state {
            type Known = #known;
            type Event = #event;
            type Store = #store_ty;
            type Replica = #replica;
            fn place(event: &#event) -> #v::Place {
                match event { #(#event::#variants(_) => #places,)* }
            }
            fn apply(known: &mut #known, event: &#event) {
                match event {
                    #(#event::#variants(e) => <#tys as #v::Part>::apply(&mut known.#names.value, e),)*
                }
            }
            fn shared_event(event: &#event) -> Option<&<#store_ty as #r::Store>::Event> {
                match event { #(#event::#variants(e) => #sharing,)* }
            }
            fn store(replica: &#replica) -> &#store_ty {
                &replica.store
            }
            fn store_mut(replica: &mut #replica) -> &mut #store_ty {
                &mut replica.store
            }
            fn read(replica: &#replica, known: &mut #known, reach: #r::Reach) -> Result<(), String> {
                let writes = #r::Writes::of(&replica.store)?;
                #(known.#shared_names = replica.#shared_names.read(&replica.store, &writes)?.known(reach);)*
                Ok(())
            }
            fn join(replica: &mut #replica, answer: &<#store_ty as #r::Store>::Answer) -> Result<(), String> {
                #r::Store::join(&mut replica.store, answer)?;
                #(replica.#shared_names.heard(&replica.store, answer)?;)*
                Ok(())
            }
            fn readings(replica: &#replica) -> Result<Vec<String>, String> {
                Ok([#(replica.#shared_names.asks(&replica.store)?,)*]
                    .into_iter()
                    .flatten()
                    .map(str::to_owned)
                    .collect())
            }
        }

        #(
            #vis struct #markers;
            impl #v::Field<#state> for #markers {
                type P = #tys;
                fn get(known: &#known) -> &#v::KnownPart<#tys> { &known.#names }
                fn put(e: <#tys as #v::Part>::Event) -> #event { #event::#variants(e) }
            }
        )*

        impl #state {
            #(
                #[must_use]
                #vis fn #names(e: <#tys as #v::Part>::Event) -> #v::Update<#state> {
                    #v::Update(vec![#event::#variants(e)])
                }
            )*
        }
    })
}

/// Each part's name, type, event variant, marker, place and whether its event is the store's, and the shared parts.
struct Gathered {
    names: Vec<Ident>,
    tys: Vec<syn::Type>,
    variants: Vec<Ident>,
    markers: Vec<Ident>,
    places: Vec<proc_macro2::TokenStream>,
    sharing: Vec<proc_macro2::TokenStream>,
    /// The shared parts, which all name one store.
    shared: Vec<(Ident, syn::Type)>,
}

fn gather(
    state: &Ident,
    fields: &syn::FieldsNamed,
    v: &proc_macro2::TokenStream,
) -> syn::Result<Gathered> {
    let mut names = Vec::new();
    let mut tys = Vec::new();
    let mut variants = Vec::new();
    let mut markers = Vec::new();
    let mut places = Vec::new();
    let mut shared = Vec::new();
    let mut sharing = Vec::new();
    for f in &fields.named {
        let name = f.ident.clone().ok_or_else(|| {
            syn::Error::new(syn::spanned::Spanned::span(f), "a part is a named field")
        })?;
        let at = place(&f.attrs, &name)?;
        let variant = Ident::new(&camel(&name.to_string()), name.span());
        markers.push(Ident::new(&format!("{state}{variant}"), name.span()));
        places.push(match &at {
            Where::View => quote!(#v::Place::View),
            Where::Device => quote!(#v::Place::Device),
            Where::Shared(s) => quote!(#v::Place::Shared(#s)),
        });
        let is_shared = matches!(at, Where::Shared(_));
        sharing.push(if is_shared {
            quote!(Some(e))
        } else {
            quote!({
                let _ = e;
                None
            })
        });
        if let Where::Shared(lit) = &at {
            shared.push((name.clone(), f.ty.clone(), lit.clone()));
        }
        names.push(name);
        tys.push(f.ty.clone());
        variants.push(variant);
    }
    let Some((_, _, first)) = shared.first() else {
        return Err(syn::Error::new(state.span(), "at least one part is shared"));
    };
    if let Some((_, _, other)) = shared.iter().find(|(_, _, s)| s.value() != first.value()) {
        return Err(syn::Error::new(
            other.span(),
            "every shared part names the one store",
        ));
    }
    let shared = shared.into_iter().map(|(name, ty, _)| (name, ty)).collect();
    Ok(Gathered {
        names,
        tys,
        variants,
        markers,
        places,
        sharing,
        shared,
    })
}

/// A part with one writer is never the shared one: a compile error, not a runtime check.
fn quote_spanned_assert(ty: &syn::Type, v: &proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    quote! {
        const _: () = assert!(
            !matches!(<#ty as #v::Part>::WRITERS, #v::Writers::One),
            "a shared part has more than one writer"
        );
    }
}
