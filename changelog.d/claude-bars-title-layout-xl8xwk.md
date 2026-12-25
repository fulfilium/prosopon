# Changelog

- Breaking, `components::Places` takes a reading of a share and no longer an `Option`, so a value that has not come and one that will not come are two things. A row whose value is on its way keeps an empty scale for its bar; a row whose value will not come has no scale, so its note stands under its name. To upgrade, ONE way: where you gave `measured` or `Places::from` `None`, give `viewtree::kit::Reading::Loading` for a value that can still come and `Reading::Error { e }` for one that will not; where you gave `Some(share)`, give `share`, and where you gave an `Option` you computed, match it to `Reading::Val { v }` or one of those two. `Places` and `Item` are no longer `Eq`, only `PartialEq`, because a reading is not.
- In a list of measured rows the names are set as text and no longer as headings, the rows stand closer, and on a wide screen the name has more of the row. A list of 14 bars at 390 points is 813 points tall, and was 1076. A program does nothing for it.
- A page's main act goes under a title that would take more than two lines beside it, so a title that is a question has the
  page's width. A short title keeps the act beside it. A few titles still take a third line, because words break whole.
  A press on the act is dropped for half a second after the act moves, as a press on a moved row already is.
