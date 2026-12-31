# Changelog

- A page that is looked at with no row in view hears a message without copying its model. `viewtree::Runtime::hear` copied the model before such a message, for the older lists that a reading may have to leave on the page; with no row in view none is left, and no other hearing used the copy. A program writes nothing for it.
