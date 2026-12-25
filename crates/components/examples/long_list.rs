//! A list of 612 rows drawn by [`components::list`], for `web/e2e/still-measure.ts`, which times the step
//! that decides whether a reading of one changed row is drawn or waits.

#[cfg(target_arch = "wasm32")]
mod page {
    use std::collections::BTreeMap;

    use components::{Answered, Title, item, list};
    use viewtree::optic::All;
    use viewtree::{Node, Program, Runtime};
    use wasm_bindgen::prelude::wasm_bindgen;

    const ROWS: u32 = 612;

    struct Long;

    impl Program for Long {
        /// How many times each row was counted.
        type Model = BTreeMap<u32, u32>;
        /// The row a reading counts once more.
        type Msg = u32;
        type Effect = ();
        type Flags = ();
        type Slot = ();
        type Sub = ();

        fn init((): ()) -> (Self::Model, Vec<()>) {
            ((0..ROWS).map(|row| (row, 0)).collect(), Vec::new())
        }

        fn update(model: &mut Self::Model, row: u32) -> Vec<()> {
            model.entry(row).and_modify(|count| *count += 1);
            Vec::new()
        }

        fn view(model: &Self::Model) -> Node<u32> {
            list(
                &All::new(),
                model,
                Answered::In,
                0,
                "long",
                "No rows.",
                &(),
                |row, count, mark, ()| {
                    item(Title::new(format!("Row {row}")).facts([format!("Counted {count} times")]))
                        .press("Count", ())
                        .draw(mark)
                },
                |row| format!("row-{row}"),
                |row, ()| *row,
            )
        }
    }

    /// The page, with the rows that the elements `1..=ids` name in view.
    #[wasm_bindgen]
    pub struct LongList(Runtime<Long>);

    #[wasm_bindgen]
    impl LongList {
        #[wasm_bindgen(constructor)]
        pub fn new(ids: u32) -> LongList {
            let (mut page, _) = Runtime::<Long>::start(());
            page.look(None, &(1..=ids).collect::<Vec<_>>());
            LongList(page)
        }

        /// The rows in view, counted from the elements the window names.
        pub fn seen(&self) -> usize {
            self.0.window().paths().len()
        }

        /// The step a reading of `row` takes: the bytes of its patches, none when it waits.
        pub fn reading(&mut self, row: u32) -> usize {
            self.0.reading(row).patches.len()
        }
    }
}
