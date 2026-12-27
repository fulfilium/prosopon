//! A struct on every tick whose fields hear each other: one declaration read as the step's equations and as the
//! machine's description.

use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote, quote_spanned};
use syn::punctuated::Punctuated;
use syn::{
    Data, DeriveInput, Error, Expr, ExprClosure, Field, Fields, Generics, Ident, Pat, Result,
    ReturnType, Token, Type,
};

use crate::{Container, missing};

pub(crate) struct Wired {
    name: Ident,
    generics: Generics,
    clock: Type,
    inputs: Vec<(Ident, Type)>,
    parts: Vec<Part>,
    out: Function,
    returns: Type,
}

/// A field: its name, and what it is given each tick.
struct Part {
    name: Ident,
    from: Vec<Source>,
}

/// One value that a part is given.
enum Source {
    /// An input or a field above, as it is.
    Wire(Ident),
    /// A function of inputs and fields above.
    Function(Function),
}

/// A closure whose arguments are the names of the wires that it takes.
struct Function {
    takes: Vec<Ident>,
    body: ExprClosure,
}

impl Function {
    fn parse(body: ExprClosure) -> Result<Self> {
        let takes = body
            .inputs
            .iter()
            .map(|pattern| {
                let inner = match pattern {
                    Pat::Type(typed) => &*typed.pat,
                    other => other,
                };
                match inner {
                    Pat::Ident(named) if named.by_ref.is_none() && named.subpat.is_none() => {
                        Ok(named.ident.clone())
                    }
                    _ => Err(Error::new_spanned(
                        pattern,
                        "each argument of this function is the name of the wire that it takes",
                    )),
                }
            })
            .collect::<Result<_>>()?;
        Ok(Self { takes, body })
    }

    /// The function at its wires. It is taken as a function pointer, so it can capture neither a wire that it does not
    /// name nor the struct.
    fn apply(&self) -> Tokens {
        let Self { takes, body } = self;
        let types: Vec<Ident> = (0..takes.len()).map(|at| format_ident!("T{at}")).collect();
        let values: Vec<Ident> = (0..takes.len()).map(|at| format_ident!("t{at}")).collect();
        quote! {{
            #[allow(clippy::too_many_arguments)]
            fn __apply<#(#types,)* O>(#(#values: #types,)* f: fn(#(#types),*) -> O) -> O {
                f(#(#values),*)
            }
            __apply(#(#takes,)* #body)
        }}
    }
}

impl Source {
    fn takes(&self) -> &[Ident] {
        match self {
            Self::Wire(name) => std::slice::from_ref(name),
            Self::Function(function) => &function.takes,
        }
    }

    fn value(&self) -> Tokens {
        match self {
            Self::Wire(name) => quote!(#name),
            Self::Function(function) => function.apply(),
        }
    }
}

/// A field's `#[part(from(..))]`.
fn from(field: &Field, name: &Ident) -> Result<Vec<Source>> {
    let mut found = None;
    for attr in field.attrs.iter().filter(|a| a.path().is_ident("part")) {
        attr.parse_nested_meta(|meta| {
            if !meta.path.is_ident("from") {
                return Err(meta.error("expected `from(..)`"));
            }
            let content;
            syn::parenthesized!(content in meta.input);
            let listed = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?;
            let sources = listed
                .into_iter()
                .map(|source| match source {
                    Expr::Closure(body) => Function::parse(body).map(Source::Function),
                    Expr::Path(path) if path.path.get_ident().is_some() => {
                        Ok(Source::Wire(path.path.require_ident()?.clone()))
                    }
                    other => Err(Error::new_spanned(
                        other,
                        "expected the name of an input or of a field above, or a function of them",
                    )),
                })
                .collect::<Result<Vec<_>>>()?;
            if found.replace(sources).is_some() {
                return Err(meta.error("a part says what it hears once"));
            }
            Ok(())
        })?;
    }
    found.ok_or_else(|| {
        Error::new(
            name.span(),
            format!("`{name}` does not say what it hears: `#[part(from(..))]`"),
        )
    })
}

/// Whether a part or `out` takes the wire that is called `name`.
fn heard(parts: &[Part], out: &Function, name: &Ident) -> bool {
    let sources = parts.iter().flat_map(|part| &part.from);
    sources.flat_map(Source::takes).any(|wire| wire == name) || out.takes.contains(name)
}

impl Wired {
    pub(crate) fn parse(input: &DeriveInput, container: Container) -> Result<Self> {
        let Container {
            clock,
            lent,
            derives,
            inputs,
            out,
            ..
        } = container;
        if lent.is_some() {
            return Err(Error::new_spanned(
                &input.ident,
                "`lent` has no meaning with `every_tick`: no store is lent, the struct names its inputs",
            ));
        }
        if !derives.is_empty() {
            return Err(Error::new_spanned(
                &input.ident,
                "`derive(..)` is for the shapes, and a struct whose parts hear each other has none",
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
                "`every_tick` takes a struct with named fields: each field's name names its wire",
            ));
        };
        let out = Function::parse(out.ok_or_else(|| {
            Error::new_spanned(
                &input.ident,
                "a struct whose parts hear each other needs `#[part(out = |..| -> T { .. })]` on the type",
            )
        })?)?;
        let ReturnType::Type(_, returns) = &out.body.output else {
            return Err(Error::new_spanned(
                &out.body,
                "`out` says the type that it returns: `|..| -> T { .. }`",
            ));
        };
        let returns = (**returns).clone();

        let mut above: Vec<&Ident> = Vec::new();
        for (name, _) in &inputs {
            if above.contains(&name) {
                return Err(Error::new_spanned(name, format!("two inputs are `{name}`")));
            }
            above.push(name);
        }
        let mut parts = Vec::new();
        for field in &fields.named {
            let name = field.ident.as_ref().expect("a named field has a name");
            if above.contains(&name) {
                return Err(Error::new_spanned(
                    name,
                    format!("`{name}` is both an input and a field"),
                ));
            }
            let from = from(field, name)?;
            for wire in from.iter().flat_map(Source::takes) {
                if !above.contains(&wire) {
                    return Err(Error::new_spanned(
                        wire,
                        format!("`{wire}` is not an input or a field above `{name}`"),
                    ));
                }
            }
            above.push(name);
            parts.push(Part {
                name: name.clone(),
                from,
            });
        }
        if let Some(unknown) = out.takes.iter().find(|wire| !above.contains(wire)) {
            return Err(Error::new_spanned(
                unknown,
                format!("`{unknown}` is not an input or a field"),
            ));
        }
        if let Some((unheard, _)) = inputs.iter().find(|(name, _)| !heard(&parts, &out, name)) {
            return Err(Error::new_spanned(
                unheard,
                format!("nobody hears `{unheard}`"),
            ));
        }
        Ok(Self {
            name: input.ident.clone(),
            generics: input.generics.clone(),
            clock: clock.ok_or_else(|| missing(input, "clock"))?,
            inputs,
            parts,
            out,
            returns,
        })
    }

    /// The wire that is called `name`, as the description says it.
    fn wire(&self, name: &Ident) -> Tokens {
        if let Some(at) = self.inputs.iter().position(|(input, _)| input == name) {
            return if self.inputs.len() == 1 {
                quote!(::clocked::wiring::Wire::Input)
            } else {
                quote!(::clocked::wiring::Wire::InputAt(#at))
            };
        }
        let at = self.parts.iter().position(|part| part.name == *name);
        let at = at.expect("every wire was found above where it is taken");
        quote!(::clocked::wiring::Wire::Part(#at))
    }

    fn wires(&self, names: &[Ident]) -> Tokens {
        let wires = names.iter().map(|name| self.wire(name));
        quote!(::std::vec![#(#wires),*])
    }

    pub(crate) fn part(&self) -> Tokens {
        let Self {
            name,
            generics,
            clock,
            inputs,
            parts,
            out,
            returns,
        } = self;
        let (implied, of, whered) = generics.split_for_impl();
        let tick = Ident::new("tick", Span::mixed_site());

        let names: Vec<&Ident> = inputs.iter().map(|(name, _)| name).collect();
        let types: Vec<&Type> = inputs.iter().map(|(_, ty)| ty).collect();
        let (taken, bound) = match (&names[..], &types[..]) {
            ([name], [ty]) => (quote!(#ty), quote!(#name)),
            _ => (quote!((#(#types,)*)), quote!((#(#names,)*))),
        };

        let steps = parts.iter().map(|Part { name, from }| {
            let values: Vec<Tokens> = from.iter().map(Source::value).collect();
            let given = if let [value] = &values[..] {
                value.clone()
            } else {
                quote!((#(#values),*))
            };
            let step = quote!(::clocked::Machine::step(&mut self.#name, #tick, #given));
            if heard(parts, out, name) {
                quote!(let #name = #step;)
            } else {
                // Only the compiler knows what the part gives, so it is the one to refuse it.
                quote_spanned!(name.span()=> ::clocked::wiring::unheard(#step);)
            }
        });
        let answer = out.apply();

        let placed = parts.iter().map(|Part { name, from }| {
            let hears = match &from[..] {
                [source] => {
                    let wires = self.wires(source.takes());
                    quote!(::clocked::wiring::Hears::One(#wires))
                }
                sources => {
                    let each = sources.iter().map(|source| self.wires(source.takes()));
                    quote!(::clocked::wiring::Hears::Each(::std::vec![#(#each),*]))
                }
            };
            let called = name.to_string();
            quote! {
                ::clocked::wiring::Placed {
                    name: ::std::string::String::from(#called),
                    hears: #hears,
                    wiring: ::clocked::Machine::wiring(&self.#name),
                }
            }
        });
        let called: Vec<String> = names.iter().map(ToString::to_string).collect();
        let out = self.wires(&out.takes);

        quote! {
            #[automatically_derived]
            impl #implied ::clocked::Machine for #name #of #whered {
                type Clock = #clock;
                type In<'tick> = #taken;
                type Out = #returns;
                fn step(
                    &mut self,
                    #tick: ::clocked::Tick<Self::Clock>,
                    #bound: Self::In<'_>,
                ) -> Self::Out {
                    #(#steps)*
                    #answer
                }

                fn wiring(&self) -> ::clocked::Wiring {
                    ::clocked::Wiring::parts::<Self>(
                        &[#(#called),*],
                        ::std::vec![#(#placed),*],
                        #out,
                    )
                }
            }
        }
    }
}
