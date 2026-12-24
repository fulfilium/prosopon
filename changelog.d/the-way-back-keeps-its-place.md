# Changelog

- The way back shows a place where the person left it, also when they scrolled the place in between. Before, a list left at 300 points could come back at 526. `sources.address` keeps where a place stood with its entry in the history (`navigation.updateCurrentEntry`), so code beside the page does not write that entry's state.
- A page's own way back, a link to the place just before this one, now goes back: the list stands where it was left, and the history does not grow. Before, it opened the list again from its top.
