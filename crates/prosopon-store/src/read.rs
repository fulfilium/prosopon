//! The stores' objects, read by the library and listed as it lists them. `join::group` puts the addresses that hold
//! one prodrome into one store and splits each store into its prodromes, and `join::list` reads every listed
//! prodrome together, so a row belongs to a prodrome and two stores that hold one id give two rows. The prices are
//! `Plan::price` of each prodrome's own plan, the order is `view::list_order_by` over them (`view::list_order`
//! among rows with none), the groups are `Plan::groups_of`, and a todo's history is the stream of its entry; this
//! module sorts and prices nothing itself.

use std::collections::BTreeMap;

use prodrome::composed::Composed;
use prodrome::dag::{Absent, Excluded, Unread as Unparsed};
use prodrome::event::{EventKind, Hash, TodoEvent};
use prodrome::fold;
use prodrome::fpl::{self, FplError, Lack, Prodrome, Stores as Members};
use prodrome::groups::{self, Groups, Located, Moves, Plan, Root};
use prodrome::join::{self, Address, Grouped, Line, Placed};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::sides::Sided;
use prodrome::view::{self, Entry};
use prodrome_wasm_exports::{Opening, Replica};

use crate::address::{Fragment, Key, Name, Part, Pin, Pricing, Route, Scope, Stores};
use crate::list::{
    Event, Fetched, LeftOut, Listing, Missing, Named, Notice, Order, Outcome, Page, Row, Standing,
    Unpriced, Unread, Wait, Why,
};
use crate::names::Cut;
use crate::note::runs;

type Composite = Composed<Todo>;

/// An address of the list as the library's join takes it, and the notices of reading it.
fn read_address(
    store: &Name,
    pin: &Pin,
    fetched: &Fetched,
) -> Result<(Address<Composite>, Vec<Notice>), String> {
    // A host is a stranger: it sends texts, and the name of each is computed. A print the host gave under
    // another name is not sent, and the page says so.
    let (named, misnamed): (Vec<_>, Vec<_>) = fetched
        .held
        .iter()
        .map(|object| (object, Hash::of_bytes(object.text.as_bytes())))
        .partition(|(object, computed)| object.hash == computed.to_hex());
    let texts: Vec<&str> = named
        .iter()
        .map(|(object, _)| object.text.as_str())
        .collect();
    let sent = serde_json::to_string(&texts).map_err(|e| e.to_string())?;
    let replica = Replica::<Composite>::composed(Opening::stranger(&sent)?)?;
    let read = replica.read()?;
    let pin = match pin {
        Pin::Any => join::Pin::Any,
        Pin::Genesis(genesis) => join::Pin::Genesis(*genesis),
    };
    let tampered = misnamed
        .into_iter()
        .map(|(object, computed)| {
            let name = Hash::new(object.hash.as_str()).map_err(|e| e.to_string())?;
            let why = Why::Unread(unread(&name, &Unparsed::Tampered(computed)));
            Ok((name, why))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let unserved = fetched
        .missing
        .iter()
        .map(|Missing { name, words }| (*name, Why::Unserved(words.clone())));
    let notices = left_out(read.excluded, unserved.chain(tampered))
        .into_iter()
        .map(|out| Notice::LeftOut {
            store: store.clone(),
            out,
        })
        .chain(match fetched.cut {
            Cut::Whole => None,
            Cut::Short => Some(Notice::Cut {
                store: store.clone(),
            }),
        })
        .collect();
    Ok((
        Address {
            dag: read.dag.clone(),
            pin,
        },
        notices,
    ))
}

/// The objects `excluded` names, and those the page did not send (`unsent`, each with why), which the library
/// knows only where something rests on them.
fn left_out(excluded: &[Excluded], unsent: impl Iterator<Item = (Hash, Why)>) -> Vec<LeftOut> {
    let mut all: BTreeMap<Hash, LeftOut> = excluded
        .iter()
        .map(|out| {
            let why = match &out.why {
                Absent::NotHeld => Why::Unlisted,
                Absent::Unread(why) => Why::Unread(unread(&out.name, why)),
                Absent::Refused(words) => {
                    Why::Unread(format!("was refused by the remote: {words}"))
                }
            };
            let resting = out.resting.len();
            let name = out.name;
            (name, LeftOut { name, why, resting })
        })
        .collect();
    for (name, why) in unsent {
        let resting = all.get(&name).map_or(0, |out| out.resting);
        all.insert(name, LeftOut { name, why, resting });
    }
    all.into_values().collect()
}

/// The library's words for a print that is not an object (`prodrome-wasm-exports`, in the notice of `join::list`).
fn unread(name: &Hash, why: &Unparsed) -> String {
    match why {
        Unparsed::Tampered(computed) => format!(
            "does not hash to its own name (tampered/corrupt): its bytes hash to {}",
            computed.to_hex()
        ),
        Unparsed::Io(_) | Unparsed::NotText | Unparsed::Unparsed(_) => {
            format!("failed to parse: {}", why.refusal(name))
        }
    }
}

/// The label of each listed part of `grouped`: its store's label where the store holds one prodrome, and
/// otherwise that label, `-`, and the first 8 characters of the genesis. Where two parts would have one label, or
/// a part of a store of several would have the label of a store, each such part takes the whole genesis, which no
/// label of 32 characters can be.
fn part_labels(grouped: &Grouped<Composite>, labels: &[Name]) -> Vec<Part> {
    let store_label = |part: &join::Part| &labels[grouped.stores[part.store].first];
    let several = |part: &join::Part| {
        grouped
            .parts
            .iter()
            .filter(|other| other.store == part.store)
            .count()
            > 1
    };
    let short: Vec<Part> = grouped
        .parts
        .iter()
        .map(|part| {
            if several(part) {
                Part::within(store_label(part), &part.genesis.to_hex()[..8])
            } else {
                Part::of(store_label(part))
            }
        })
        .collect();
    grouped
        .parts
        .iter()
        .zip(&short)
        .map(|(part, label)| {
            let twice = short.iter().filter(|other| *other == label).count() > 1;
            let a_store =
                several(part) && labels.iter().any(|name| name.as_str() == label.as_str());
            if twice || a_store {
                Part::within(store_label(part), &part.genesis.to_hex())
            } else {
                label.clone()
            }
        })
        .collect()
}

/// What each todo says, by its prodrome: the body of its content record where it has one, and the text of its
/// `Created` otherwise.
fn texts(folded: &registers::Folded<TodoEvent<Todo>>, now: Datetime) -> BTreeMap<Located, String> {
    let mut texts = BTreeMap::new();
    for (genesis, prodrome) in folded.prodromes() {
        for (todo, stamps) in prodrome {
            for stamp in stamps {
                if let EventKind::Created { text, .. } = &stamp.event.kind {
                    texts.insert(
                        (fold::prodrome_of(genesis.as_ref()), todo.clone()),
                        text.clone(),
                    );
                }
            }
        }
        for (todo, records) in fold::content(prodrome, fpl::instant_of(now)) {
            let body: Vec<&str> = records.iter().map(|r| r.payload.body.as_str()).collect();
            let body = body.join(" | ");
            if !body.is_empty() {
                texts.insert((fold::prodrome_of(genesis.as_ref()), todo), body);
            }
        }
    }
    texts
}

/// The list order: rows with a price first, lowest first, then rows with none in each row's own value.
fn order(
    price: impl Fn(&Entry<TodoEvent<Todo>>) -> Option<f64>,
    a: &Entry<TodoEvent<Todo>>,
    b: &Entry<TodoEvent<Todo>>,
) -> std::cmp::Ordering {
    match (price(a), price(b)) {
        (None, None) => view::list_order(a, b),
        _ => view::list_order_by(&price, |_| (), a, b),
    }
}

/// What a row waits on, and what waits on it, as the page says it: a row of the list is linked, and a todo that
/// no row holds is named with the reason.
struct Waits<'a> {
    /// The label of each part, where the list shows several; a todo is then named by its part and its id.
    shown: Option<&'a [Part]>,
    keys: &'a [Key],
    scope: &'a Scope,
}

impl Waits<'_> {
    fn within(&self, part: usize, id: &str) -> String {
        match self.shown {
            Some(parts) => format!("{}/{id}", parts[part]),
            None => id.to_owned(),
        }
    }

    fn loaded(&self, row: usize) -> Wait {
        let key = &self.keys[row];
        Wait::Loaded {
            label: key.to_string(),
            href: Fragment {
                route: Route::Todo(key.clone()),
                scope: self.scope.clone(),
            }
            .to_string(),
        }
    }

    fn of(&self, line: &Line<TodoEvent<Todo>>) -> Vec<Wait> {
        line.waits
            .iter()
            .map(|wait| match wait {
                join::Wait::Loaded { row } => self.loaded(*row),
                join::Wait::Unheld { part, key } => Wait::Unheld {
                    label: self.within(*part, key),
                },
                join::Wait::Elsewhere { store, entity } => Wait::Elsewhere {
                    label: format!("{}/{entity}", qualifier(store)),
                },
            })
            .collect()
    }

    fn by(&self, line: &Line<TodoEvent<Todo>>) -> Vec<Wait> {
        line.by.iter().map(|row| self.loaded(*row)).collect()
    }
}

/// The qualifier of a reference to a store that the list does not hold: a genesis by its first 12 characters.
fn qualifier(store: &str) -> String {
    Hash::new(store).map_or_else(
        |_| store.to_owned(),
        |genesis| format!("{}…", crate::list::short(&genesis)),
    )
}

/// What the library read of the stores together, with what the page needs to say of each row.
struct Reading<'a> {
    folded: registers::Folded<TodoEvent<Todo>>,
    texts: BTreeMap<Located, String>,
    plans: Plans,
    parts: &'a [Part],
    waits: Waits<'a>,
}

impl Reading<'_> {
    fn price(&self, entry: &Entry<TodoEvent<Todo>>) -> Option<f64> {
        self.plans
            .of(entry)
            .and_then(|plan| plan.price(&groups::located(entry)))
    }

    fn said(&self, at: &Located) -> Named {
        Named {
            id: at.1.as_str().to_owned(),
            text: self.texts.get(at).cloned().unwrap_or_default(),
        }
    }

    fn groups(&self, entry: &Entry<TodoEvent<Todo>>) -> Vec<Named> {
        self.plans
            .of(entry)
            .into_iter()
            .flat_map(|plan| plan.groups_of(&groups::located(entry)))
            .map(|at| self.said(at))
            .collect()
    }

    fn row(&self, line: &Line<TodoEvent<Todo>>, key: &Key, scope: &Scope) -> Row {
        let entry = &line.entry;
        Row {
            todo: self.said(&groups::located(entry)),
            store: self.parts[line.part].to_string(),
            price: self.price(entry),
            groups: self.groups(entry),
            waits: self.waits.of(line),
            href: Fragment {
                route: Route::Todo(key.clone()),
                scope: scope.clone(),
            }
            .to_string(),
        }
    }

    fn page(&self, line: &Line<TodoEvent<Todo>>) -> Page {
        let entry = &line.entry;
        let standing = if entry.is_open() {
            Standing::Open(self.price(entry))
        } else {
            Standing::Closed
        };
        let order = self
            .plans
            .unpriced(entry)
            .map_or(Order::Priced, Order::Unpriced);
        Page {
            todo: self.said(&groups::located(entry)),
            part: self.parts[line.part].clone(),
            order,
            standing,
            groups: self.groups(entry),
            waits: self.waits.of(line),
            waited_by: self.waits.by(line),
            history: self
                .folded
                .stream(&entry.genesis, &entry.key)
                .iter()
                .map(|stamp| Event {
                    at: fpl::iso(fpl::instant_of(stamp.event.header.at)),
                    kind: stamp.event.kind_name(),
                    actor: stamp.event.header.actor.as_str().to_owned(),
                    note: runs(note(&stamp.event)),
                    object: stamp.name,
                })
                .collect(),
        }
    }
}

/// The note of an event. A record's is the note its content carries.
fn note(event: &TodoEvent<Todo>) -> &str {
    match &event.kind {
        EventKind::Created { note, .. }
        | EventKind::Completed { note }
        | EventKind::Cancelled { note }
        | EventKind::Reopened { note }
        | EventKind::Tended { note }
        | EventKind::SpecRevised { note, .. }
        | EventKind::EffectsRevised { note, .. } => note,
        EventKind::EntryRevised(e) => &e.note,
        EventKind::Authored(payload) => &payload.note,
    }
}

/// The addresses that the library reads, the index of each in `labels`, and what the page says of reading them
/// and of the stores whose reading failed.
fn addresses(
    outcomes: &[&Outcome],
    stores: &Stores,
    labels: &[Name],
) -> (Vec<Address<Composite>>, Vec<usize>, Vec<Notice>) {
    let mut notices = Vec::new();
    let mut addresses = Vec::new();
    let mut at = Vec::new();
    for (index, ((outcome, label), store)) in
        outcomes.iter().zip(labels).zip(stores.iter()).enumerate()
    {
        let read = match outcome {
            Outcome::Fetched(fetched) => read_address(label, &store.pin, fetched),
            Outcome::Failed(words) => Err(words.clone()),
        };
        match read {
            Ok((address, own)) => {
                addresses.push(address);
                at.push(index);
                notices.extend(own);
            }
            Err(words) => notices.push(Notice::Unread {
                store: label.clone(),
                words,
            }),
        }
    }
    (addresses, at, notices)
}

/// The plan of `entries` under the objective `at`, a group of any store of `set`.
fn plan_under(
    entries: &[Entry<TodoEvent<Todo>>],
    at: &Located,
    now: Datetime,
    set: &Members,
) -> Result<Plan, FplError> {
    Plan::read_with(entries, at, fpl::instant_of(now), &Moves::of(entries), set)
}

/// The plan of one store under its own root: the plan under the one group that no group of the store names. A
/// store with no one root has no objective, and its plan has no price.
fn own_plan(
    entries: &[Entry<TodoEvent<Todo>>],
    store: &Prodrome,
    now: Datetime,
    set: &Members,
) -> Result<Plan, FplError> {
    let instant = fpl::instant_of(now);
    match Groups::read(entries, instant, set).root(store) {
        Root::One(root) => plan_under(entries, &(store.clone(), root), now, set),
        Root::Several(_) | Root::Missing => {
            Plan::read_unpriced(entries, instant, &Moves::of(entries), set)
        }
    }
}

/// What prices the listed todos: a plan for each listed store, or one plan for all of them.
enum Plans {
    /// Each store's todos under its own root.
    Own(BTreeMap<Prodrome, Plan>),
    /// Every listed todo under one objective.
    Under(Plan),
}

impl Plans {
    fn of(&self, entry: &Entry<TodoEvent<Todo>>) -> Option<&Plan> {
        match self {
            Plans::Own(plans) => plans.get(&fold::prodrome_of(entry.genesis.as_ref())),
            Plans::Under(plan) => Some(plan),
        }
    }

    /// Why the entry's store gives no price: only a store read under its own root can lack its root.
    fn unpriced(&self, entry: &Entry<TodoEvent<Todo>>) -> Option<Unpriced> {
        match self {
            Plans::Own(_) => self
                .of(entry)
                .and_then(|plan| unpriced(plan, &fold::prodrome_of(entry.genesis.as_ref()))),
            Plans::Under(_) => None,
        }
    }
}

/// How a member that no listed store holds is named on the page: a store by the qualifier the reference wrote, and
/// a todo by its genesis and key.
fn lacking(lack: &Lack) -> String {
    match lack {
        Lack::Store { store, entity } => format!("{}/{entity}", qualifier(store)),
        Lack::Entity(node) => match &node.prodrome {
            Prodrome::Genesis(genesis) => format!("{}…/{}", crate::list::short(genesis), node.key),
            Prodrome::Legacy => node.key.clone(),
        },
    }
}

/// The entries of the lines whose part `keep` keeps, open or closed: a completed or cancelled member still counts
/// toward its group, so the plan is read over all of them.
fn entries_of(
    listed: &join::Listed<TodoEvent<Todo>>,
    keep: impl Fn(usize) -> bool,
) -> Vec<Entry<TodoEvent<Todo>>> {
    listed
        .lines
        .iter()
        .filter(|line| keep(line.part))
        .map(|line| line.entry.clone())
        .collect()
}

/// The plans of what the list shows, and a notice for each store that has no price, or for the objective that no
/// listed store holds as a group, and for each member of its tree that no listed store holds. Those read as the
/// identity.
fn plans(
    grouped: &Grouped<Composite>,
    listed: &join::Listed<TodoEvent<Todo>>,
    parts: &[Part],
    now: Datetime,
    pricing: &Pricing,
) -> Result<(Plans, Vec<Notice>), Unread> {
    let library = |e: FplError| Unread::Library(e.to_string());
    match pricing {
        Pricing::Own => {
            let mut plans = BTreeMap::new();
            let mut notices = Vec::new();
            for (index, part) in grouped.parts.iter().enumerate() {
                if part.listing != join::Listing::Listed {
                    continue;
                }
                let entries = entries_of(listed, |line| line == index);
                let plan = own_plan(&entries, &part.prodrome, now, &listed.set).map_err(library)?;
                if let Some(why) = unpriced(&plan, &part.prodrome) {
                    notices.push(Notice::Unpriced {
                        part: parts[index].clone(),
                        why,
                    });
                }
                plans.insert(part.prodrome.clone(), plan);
            }
            Ok((Plans::Own(plans), notices))
        }
        Pricing::Under(objective) => {
            let at = (Prodrome::Genesis(objective.genesis), objective.id.clone());
            let plan = plan_under(&entries_of(listed, |_| true), &at, now, &listed.set)
                .map_err(library)?;
            let notices = if plan.group(&at).is_some() {
                let labels: Vec<String> = plan.lacks(&at).iter().map(lacking).collect();
                if labels.is_empty() {
                    Vec::new()
                } else {
                    vec![Notice::Lacking { labels }]
                }
            } else {
                vec![Notice::NoObjective {
                    objective: objective.clone(),
                }]
            };
            Ok((Plans::Under(plan), notices))
        }
    }
}

impl Listing {
    /// The open todos of what the hosts served, at `now`. An object that does not hash to its name, or is not an
    /// object, is left out with everything that rests on it, as the library's `Replica` reads it. A store that
    /// could not be read, or whose genesis the link pins and it does not hold, is a notice, and the other
    /// stores are listed.
    pub fn read(outcomes: &[&Outcome], scope: &Scope, now: Datetime) -> Result<Self, Unread> {
        let labels = scope.stores.labels();
        let (addresses, at, mut notices) = addresses(outcomes, &scope.stores, &labels);
        let grouped = join::group(addresses);
        for (place, index) in grouped.placed.iter().zip(&at) {
            if let Placed::Unpinned { wanted, held } = place {
                notices.push(Notice::Unpinned {
                    store: labels[*index].clone(),
                    wanted: *wanted,
                    held: held.clone(),
                });
            }
        }
        if grouped.stores.is_empty() {
            let several = labels.len() > 1;
            let words: Vec<String> = notices.iter().map(|n| n.said(several)).collect();
            return Err(Unread::Nothing(words.join("; ")));
        }
        let named: Vec<Name> = at.iter().map(|index| labels[*index].clone()).collect();
        for store in grouped
            .stores
            .iter()
            .filter(|store| !store.others.is_empty())
        {
            let stores = store.addresses().map(|a| named[a].clone()).collect();
            notices.push(Notice::Joined { stores });
        }
        let parts = part_labels(&grouped, &named);
        for (part, label) in grouped.parts.iter().zip(&parts) {
            if part.listing == join::Listing::BesideLegacy {
                notices.push(Notice::Hidden {
                    part: label.clone(),
                });
            }
        }

        let library = |e: &dyn std::fmt::Display| Unread::Library(e.to_string());
        let listed = join::list(&grouped, now, &Untrusted::none()).map_err(|e| library(&e))?;
        let (nodes, _) = Composite::sides(grouped.union.nodes().map_err(|e| library(&e))?);
        let (plans, unpriced) = plans(&grouped, &listed, &parts, now, &scope.pricing)?;
        notices.extend(unpriced);

        let listed_parts = grouped
            .parts
            .iter()
            .filter(|part| part.listing == join::Listing::Listed)
            .count();
        let shown = (listed_parts > 1).then_some(parts.as_slice());
        let keys: Vec<Key> = listed
            .lines
            .iter()
            .map(|line| Key {
                part: shown.map(|parts| parts[line.part].clone()),
                id: line.entry.key.clone(),
            })
            .collect();
        let folded = registers::fold(&nodes);
        let reading = Reading {
            texts: texts(&folded, now),
            folded,
            plans,
            parts: &parts,
            waits: Waits {
                shown,
                keys: &keys,
                scope,
            },
        };
        let mut sorted: Vec<usize> = (0..listed.lines.len()).collect();
        sorted.sort_by(|a, b| {
            order(
                |entry| reading.price(entry),
                &listed.lines[*a].entry,
                &listed.lines[*b].entry,
            )
        });
        let rows = sorted
            .iter()
            .filter(|index| listed.lines[**index].entry.is_open())
            .map(|index| reading.row(&listed.lines[*index], &keys[*index], scope))
            .collect();
        let pages = sorted
            .iter()
            .map(|index| (keys[*index].clone(), reading.page(&listed.lines[*index])))
            .collect();
        Ok(Listing {
            stores: labels,
            notices,
            rows,
            pages,
        })
    }
}

/// Why `plan` gives no price, where it gives none.
fn unpriced(plan: &Plan, store: &Prodrome) -> Option<Unpriced> {
    match plan.root(store) {
        Root::One(_) => None,
        Root::Missing => Some(Unpriced::NoRoot),
        Root::Several(roots) => Some(Unpriced::Several(
            roots.iter().map(|id| id.as_str().to_owned()).collect(),
        )),
    }
}
