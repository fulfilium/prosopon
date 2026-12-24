# Changelog

- Breaking: `Effect::Keep` says whose its things are and `Input::Added` carries it (`viewtree::Whose`), and `device.ts`'s `keep(things, whose)` takes the same. A thing from outside that is kept no longer moves a page that is scrolled up, and a keep of the person's is named to `writes` by the library. To upgrade, pass `Whose::Person` for what the person made and `Whose::Outside` for what came from others, bind or skip `whose` where a program matches `Added`, and delete any code of your own that named kept things to `writes` or read `Added` as other than what its `at()` says.
- `ReadAt::News`: a message of others that is never a load.
- `Effect::Forget` commits in the task that asks, so what was forgotten is gone though the tab is shut at once.
