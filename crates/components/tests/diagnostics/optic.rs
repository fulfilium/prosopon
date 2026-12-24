// A page draws a part of its state through `over`, and passes the part's own type where the way into it goes.
use viewtree::optic::over;
use viewtree::view;

struct State;
struct Sheet;

fn main() {
    let _ = over(
        &Sheet,
        &State,
        0,
        &(),
        |(), (), _, ()| view! { P "para" ["Shut"] },
        |()| String::new(),
        |(), c: ()| c,
    );
}
