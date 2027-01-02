//! The **layout battery's registry**, pinned.
//!
//! # Why this test exists
//!
//! §864 converted this battery from one declaration per command to
//! **one table per file** — the `commands!` table of the derive. A
//! conversion that changed a single id, a label, a layer, an icon, a menu
//! path, a parameter or a flag would be a conversion that changed the
//! tree.
//!
//! So the tree's own registry is **pinned**: every command of this battery
//! is written down here — its id, its label, its area, its capability, its
//! layer, its icon, its documentation, its chord, its menu, its parameters
//! and its flags — and this test says whether the registry still says it.
//!
//! The snapshot was taken **before** the conversion, from the registry
//! itself. So the test is not a description of what the table says; it is
//! a description of **what the tree was**, and the table has to agree with
//! it.
//!
//! # Why it is here and not in the battery
//!
//! A battery's own test binary sees **no commands**: the plugin's items
//! are behind its anchor, and the anchor keeps them for a program that
//! links the plugin. The studio links the batteries, so the studio's
//! ecosystem is where the registry of a battery can be read.

#![cfg(feature = "layout")]

use craftkit_sdk::command::CommandSpec;

/// The commands of the layout battery, as the registry held them.
///
/// **The snapshot**: taken before the conversion, from the registry.
const EXPECTED: &[&str] = &[
    r##"layout.alternate.set | Set | layout | command | layout | rect | **Say** which alternate layout a page or a spread takes. | - | layout | node(node-ref)! help="The page or the spread.",layout(text)! help="The layout: one of the tree's layouts, or an empty text to take the saying away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.article.add | Add | layout | command | layout | plus | **Add** items to an article, in the order they are given. | - | layout | article(node-ref)! help="The article.",items(json)? help="The items." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.article.delete | Delete | layout | command | layout | minus | **Delete** an article. | - | layout | article(node-ref)! help="The article." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.article.new | New | layout | command | layout | plus | **New** article in a document. | - | layout | document(node-ref)! help="The document.",name(text)? help="The name of the article.",items(json)? help="The items it holds, in the order they are in." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.article.options | Options | layout | command | layout | pencil | The **options** of an article: its name, whether it is exported and the order of its items. | - | layout | article(node-ref)! help="The article.",to(text)? help="Its new name.",export(bool)? help="Whether it is exported.",order(json)? help="The order of its items: these come first, and the rest follow." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.article.remove | Remove | layout | command | layout | minus | **Take** items out of an article. | - | layout | article(node-ref)! help="The article.",items(json)? help="The items." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.asset.add | Add | layout | command | layout | plus | Put an **asset** in a document: a file the document places. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it.",path(text)! help="Where the file is, relative to the document.",kind(text)? help="What kind of file it is: `image`, `eps`, `font`, …" | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.book.build | Build | layout | command | layout | plus | **Build** a book from documents. | - | layout | document(node-ref)! help="The document the book goes in.",name(text)! help="What to call the book.",documents(json)! help="The documents the book is built from, in order." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.bookmark.add | Add | layout | command | layout | tag | **Add** a bookmark to a document. | - | layout | document(node-ref)! help="The document.",name(text)? help="The name of the bookmark.",page(number)? help="The page it names, counted from one." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.bookmark.delete | Delete | layout | command | layout | minus | **Delete** a bookmark. | - | layout | bookmark(node-ref)! help="The bookmark." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.bookmark.rename | Rename | layout | command | layout | pencil | **Rename** a bookmark. | - | layout | bookmark(node-ref)! help="The bookmark.",name(text)! help="Its new name." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.button.action.add | Add | layout | command | layout | plus | **Add** an action to an event of a button. | - | layout | field(node-ref)! help="The button form field.",event(text)? help="The event the action is added to: `releaseOrTap`, `release`, `tap`, `click`, `rollOver`, `rollOff`, `focus` or `blur`; `releaseOrTap` without one.",index(number)? help="Where in the event's list it goes; the end without one.",action(json)! help="The action: `{action: kind, …}`.",enabled(bool)? help="Whether the action runs; true without one." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.button.action.kinds | Kinds | layout | command | layout | list | **The events and the actions** a button can carry: the closed tables. | - | layout |  | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.button.action.move | Move | layout | command | layout | move | **Move** one action of an event of a button to another place in its list. | - | layout | field(node-ref)! help="The button form field.",event(text)? help="The event the action is in; `releaseOrTap` without one.",from(number)! help="Where in the event's list the action is.",to(number)! help="Where it goes in the list." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.button.action.remove | Remove | layout | command | layout | minus | **Remove** one action of an event of a button. | - | layout | field(node-ref)! help="The button form field.",event(text)? help="The event the action is in; `releaseOrTap` without one.",index(number)! help="Where in the event's list the action is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.button.action.set | Set | layout | command | layout | pencil | **Change** one action of an event of a button, or switch it off. | - | layout | field(node-ref)! help="The button form field.",event(text)? help="The event the action is in; `releaseOrTap` without one.",index(number)! help="Where in the event's list the action is.",action(json)? help="The action's fields, written over the ones it has.",enabled(bool)? help="Whether the action runs." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.button.read | Read | layout | command | layout | list | **Read** the events of a button and their actions, in order. | - | layout | field(node-ref)! help="The button form field." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.document.add | Add | layout | command | layout | plus | Put a **document** in the document. | - | layout | name(text)! help="What to call it." | mutates=true | undoable=true | journal=true | example=true"##,
    r##"layout.document.articles | Articles | layout | command | layout | list | The **articles** of a document: their names, their items and whether they are exported. | - | layout | document(node-ref)! help="The document." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.document.bleed | Bleed | layout | command | layout | rect | **Set** the bleed of a document. | - | layout | document(node-ref)! help="The document.",top(number)? help="The room at the top of the page.",bottom(number)? help="The room at the bottom of the page.",left(number)? help="The room at the left of the page.",right(number)? help="The room at the right of the page." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.document.bookmarks | Bookmarks | layout | command | layout | list | The **bookmarks** of a document: the names and the pages they name. | - | layout | document(node-ref)! help="The document." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.document.links | Links | layout | command | layout | list | The **links** of the stories of a document, and which of them are out of date. | - | layout | document(node-ref)! help="The document." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.font.composite.add | Add | layout | command | layout | plus | **Add** a composite font to a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it.",entries(json)! help="Its entries, as a list of objects with `characters` and `family`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.form.field.add | Add | layout | command | layout | plus | **Add** a form field to a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it.",kind(text)! help="What kind of field it is: `text`, `checkbox`, `radio`, `combo`, `list`, `button` or `signature`.",value(text)? help="The value of the field, when it has one." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.frame.fit.set | Set | layout | command | layout | rect | **Fit** a frame to its text. | - | layout | frame(node-ref)! help="The frame.",fit(text)! help="What to fit: `none`, `height`, `width` or `both`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.frame.flex.set | Set | layout | command | layout | align | **Lay out** the children of a frame by a flex rule. | - | layout | frame(node-ref)! help="The frame.",direction(text)! help="The direction of the flex rule: `row` or `column`.",gap(number)? help="The gap between the children, in points; none is no gap.",justify(text)? help="Where the row or the column sits inside the frame: `start`, `centre` or `end`.",align(text)? help="Where each child sits across the direction: `start`, `centre` or `end`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.frame.grid.set | Set | layout | command | layout | rect | **Lay** a frame's text on a baseline grid, or take the grid away. | - | layout | frame(node-ref)! help="The frame.",increment(number)? help="The grid's increment, in points; no increment is no grid." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.frame.primary.set | Set | layout | command | layout | list | **Make** a frame the primary text frame of its document. | - | layout | frame(node-ref)! help="The frame." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.frame.thread.set | Set | layout | command | layout | plus | **Thread** a frame's text to the next frame, or break the thread. | - | layout | frame(node-ref)! help="The frame.",next(node-ref)? help="The frame the text continues in; no frame breaks the thread." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.frame.wrap.set | Set | layout | command | layout | rect | **Wrap** a frame's text at the frame's own width. | - | layout | frame(node-ref)! help="The frame.",wrap(bool)! help="Whether the frame's text is wrapped at its width." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.guide.add | Add | layout | command | layout | ruler | **Add** a guide to a page. | - | layout | page(node-ref)? help="The page it goes on.",spread(node-ref)? help="The spread it goes on, when the page is not named.",orientation(text)! help="`horizontal`, `vertical` or `both`.",position(number)? help="Where it stands.",x(number)? help="The x of a guide in **both** directions.",y(number)? help="The y of a guide in **both** directions.",at(number)? help="The x of a horizontal guide, which is where the page is found.",spread_guide(bool)? help="Whether it crosses the pasteboard.",liquid(bool)? help="Whether it is a liquid guide." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.guide.create | Create | layout | command | layout | ruler | **Create** the guides of a page: a grid of them, across the page or across its margins. | - | layout | spread(node-ref)! help="The spread the pages are in.",page(node-ref)? help="The page, when it is not every page of the spread.",rows(number)? help="The rows the page is cut into.",columns(number)? help="The columns the page is cut into.",row_gutter(number)? help="The room between the rows.",column_gutter(number)? help="The room between the columns.",fit_to(text)? help="`margins` — the default — or `page`.",remove_existing(bool)? help="Whether the guides that are there are cleared first." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.guide.delete | Delete | layout | command | layout | minus | **Delete** a guide. | - | layout | guide(node-ref)! help="The guide." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.guide.delete.all | All | layout | command | layout | minus | **Delete** every guide of a spread. | - | layout | spread(node-ref)! help="The spread." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.guide.list | List | layout | command | layout | list | The **guides** of a spread: every guide of every page of it, as the spread holds them. | - | layout | spread(node-ref)! help="The spread." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.guide.move | Move | layout | command | layout | ruler | **Move** a guide to another place. | - | layout | guide(node-ref)! help="The guide.",position(number)! help="Where it stands now." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.add | Add | layout | command | layout | plus | Put an **item** in a spread. | - | layout | spread(node-ref)! help="The spread it goes in.",name(text)! help="What to call it.",kind(text)? help="What kind of item it is.",shape(text)? help="Its shape: `rectangle`, `ellipse`, `polygon`, `line`, `path`.",rect(json)? help="Where it is, as `{x, y, width, height}`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.align | Align | layout | command | layout | align | **Align** a set of items on one edge or one centre line of their common box. | - | layout | items(json)! help="The items to align: at least two.",edge(text)? help="The edge or centre line: `left`, `hcenter`, `right`, `top`, `vcenter` or `bottom`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.alt | Alt | layout | command | layout | pencil | **Say** what an item is: its alt text. | - | layout | item(node-ref)! help="The item.",alt(text)! help="What the item says it is. An empty text takes the alt text away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.anchor.set | Set | layout | command | layout | link | **Anchor** an item to a frame. | - | layout | item(node-ref)! help="The item.",frame(node-ref)! help="The frame it is anchored to." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.back | Back | layout | command | layout | arrows | **Send** an item to the **back**. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.backward | Backward | layout | command | layout | arrows | **Move** an item **one step** towards the back. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.bevel.set | Set | layout | command | layout | paint | **Set** an item's bevel. | - | layout | item(node-ref)! help="The item.",size(number)? help="How wide the bevel is, in points.",depth(number)? help="How deep the bevel is, as a percentage.",angle(number)? help="The angle the light comes from, in degrees.",global_light(bool)? help="Whether the bevel follows the document's global light.",highlight(text)? help="The colour of the highlight, as `#rrggbb`.",highlight_opacity(number)? help="How solid the highlight is, from zero to one.",shadow(text)? help="The colour of the shadow, as `#rrggbb`.",shadow_opacity(number)? help="How solid the shadow is, from zero to one." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.distribute | Distribute | layout | command | layout | align | **Distribute** a set of items evenly between the first and the last along an axis. | - | layout | items(json)! help="The items to distribute: at least three.",axis(text)? help="The axis: `horizontal` or `vertical`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.feather.set | Set | layout | command | layout | paint | **Feather** an item, or take the feathering away. | - | layout | item(node-ref)! help="The item.",width(number)! help="How wide the feathering is, in points; zero is none." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.fill | Fill | layout | command | layout | paint | **Fill** an item with a colour — or take the fill away. | - | layout | item(node-ref)! help="The item.",colour(text)? help="The colour of the fill. An empty colour takes the fill away; without one, the fill stays as it is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.flip.set | Set | layout | command | layout | rect | **Flip** an item about its middle. | - | layout | item(node-ref)! help="The item.",horizontal(bool)? help="Whether it is flipped horizontally.",vertical(bool)? help="Whether it is flipped vertically." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.forward | Forward | layout | command | layout | arrows | **Move** an item **one step** towards the front. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.front | Front | layout | command | layout | arrows | **Bring** an item to the **front**. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.glow.set | Set | layout | command | layout | paint | **Set** an item's glow. | - | layout | item(node-ref)! help="The item.",inner(bool)? help="Whether it is an inner glow.",opacity(number)? help="How solid the glow is, from zero to one.",size(number)? help="How much the glow is softened by, in points.",spread(number)? help="How much of the glow is spread, as a percentage.",choke(number)? help="How much of an inner glow is choked, as a percentage.",centre(bool)? help="Whether an inner glow glows from the centre.",colour(text)? help="The colour of the glow, as `#rrggbb`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.group | Group | layout | command | layout | group | **Group** items. | - | layout | items(json)! help="The items to group: at least two.",name(text)? help="What to call the group." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.hide | Hide | layout | command | layout | minus | **Hide** an item. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.inner.shadow.set | Set | layout | command | layout | paint | **Set** an item's inner shadow. | - | layout | item(node-ref)! help="The item.",distance(number)? help="How far the shadow is moved, in points.",angle(number)? help="The angle the light comes from, in degrees.",opacity(number)? help="How solid the shadow is, from zero to one.",size(number)? help="How much the shadow is softened by, in points.",choke(number)? help="How much of the shadow is choked, as a percentage.",colour(text)? help="The colour of the shadow, as `#rrggbb`.",global_light(bool)? help="Whether the shadow follows the document's global light." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.layer | Layer | layout | command | layout | plus | Put an item **on a layer**. | - | layout | item(node-ref)! help="The item.",layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.link | Link | layout | command | layout | link | **Set** the link of an item: a target outside the document. | - | layout | item(node-ref)! help="The item.",target(text)! help="The target: `https://example.com` or `mailto:ann@example.com`. Without it, the link is taken away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.list | List | layout | command | layout | list | **Read** the items of a spread, in the order they are drawn. | - | layout | spread(node-ref)! help="The spread." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.item.lock | Lock | layout | command | layout | lock | **Lock** an item. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.move | Move | layout | command | layout | arrows | **Move** an item: the position of its rectangle. | - | layout | item(node-ref)! help="The item.",x(number)! help="Where it goes, across the spread.",y(number)! help="Where it goes, down the page." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.opacity | Opacity | layout | command | layout | paint | **Set** the opacity of an item. | - | layout | item(node-ref)! help="The item.",opacity(number)! help="The opacity, as a percentage: from zero to a hundred." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.page.link | Link | layout | command | layout | link | **Set** the link of an item to a **page** of the document. | - | layout | item(node-ref)! help="The item.",page(node-ref)? help="The page it points at. Without it, the link to a page is taken away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.paint.swap | Swap | layout | command | layout | paint | **Swap** the fill and the stroke of an item. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.radius | Radius | layout | command | layout | rect | **Round** the corners of an item. | - | layout | item(node-ref)! help="The item.",radius(number)! help="The radius of the corners, in points." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.rename | Rename | layout | command | layout | pencil | **Rename** an item. | - | layout | item(node-ref)! help="The item.",name(text)! help="What to call it." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.repeat | Repeat | layout | command | layout | plus | **Repeat** an item: copies of it along a direction. | - | layout | item(node-ref)! help="The item.",count(number)! help="How many copies: a whole number above zero.",dx(number)? help="How far across a copy stands from the one before it.",dy(number)? help="How far down a copy stands from the one before it." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.rotate | Rotate | layout | command | layout | rect | **Turn** an item. | - | layout | item(node-ref)! help="The item.",degrees(number)! help="The turn, in degrees. A turn of ninety is a quarter turn, and the turn is clockwise on the page." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.satin.set | Set | layout | command | layout | paint | **Set** an item's satin. | - | layout | item(node-ref)! help="The item.",opacity(number)? help="How solid the satin is, from zero to one.",angle(number)? help="The angle the light comes from, in degrees.",distance(number)? help="How far the satin is moved, in points.",size(number)? help="How much the satin is softened by, in points.",invert(bool)? help="Whether the satin is inverted.",colour(text)? help="The colour of the satin, as `#rrggbb`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.scale | Scale | layout | command | layout | rect | **Scale** an item. | - | layout | item(node-ref)! help="The item.",factor(number)! help="The factor: twice is twice as big." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.shadow | Shadow | layout | command | layout | paint | **Give** an item a shadow. | - | layout | item(node-ref)! help="The item.",angle(number)! help="The **angle** the light comes from, in degrees.",distance(number)! help="The **distance** the shadow is moved, in points.",blur(number)? help="The **blur** the shadow is softened by, in points.",colour(text)? help="The **colour** of the shadow, as `#rrggbb`.",opacity(number)? help="The **opacity** of the shadow, from zero to one." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.shear.set | Set | layout | command | layout | rect | **Shear** an item: the slant of its shape, in degrees. | - | layout | item(node-ref)! help="The item.",degrees(number)! help="The shear, in degrees, from minus eighty-five to eighty-five." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.show | Show | layout | command | layout | plus | **Show** an item. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.state.set | Set | layout | command | layout | rect | **Set** the state a multi-state item is in. | - | layout | item(node-ref)! help="The item.",state(text)! help="The state the item is in." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.story | Story | layout | command | layout | plus | Put a **story** in an item: the text the frame shows. | - | layout | item(node-ref)! help="The item.",story(node-ref)! help="The story." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.stroke | Stroke | layout | command | layout | paint | **Stroke** an item with a colour — or take the stroke away. | - | layout | item(node-ref)! help="The item.",colour(text)? help="The colour of the stroke. An empty colour takes the stroke away; without one, the stroke stays as it is.",weight(number)? help="The **weight** of the stroke, in points. Without one, the weight stays as it is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.style | Style | layout | command | layout | plus | **Put** an item on a style — or take it off. | - | layout | item(node-ref)! help="The item.",style(node-ref)? help="The style it is on. Without one, the item is on no style." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.transform.clear | Clear | layout | command | layout | trash | **Clear** the transformations of an item: its rotation, its shear and its flip. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.ungroup | Ungroup | layout | command | layout | minus | **Ungroup** a group: the items go back where the group stood. | - | layout | group(node-ref)! help="The group." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.item.unlock | Unlock | layout | command | layout | lock | **Unlock** an item. | - | layout | item(node-ref)! help="The item." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.active | Active | layout | command | layout | pencil | **Make** a layer the active one. | - | layout | layer(node-ref)! help="The layer that is active." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.add | Add | layout | command | layout | plus | Put a **layer** in a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="The layer's name.",color(text)? help="Its colour, as a name or a number." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.delete | Delete | layout | command | layout | minus | **Delete** a layer. | - | layout | layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.duplicate | Duplicate | layout | command | layout | copy | **Duplicate** a layer: the copy carries copies of the items on it. | - | layout | layer(node-ref)! help="The layer to duplicate.",name(text)? help="What to call the copy; the original's name and \" (copy)\" when it is not given." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.hide | Hide | layout | command | layout | minus | **Hide** a layer: what is on it is not drawn. | - | layout | layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.lock | Lock | layout | command | layout | lock | **Lock** a layer: what is on it may not be edited. | - | layout | layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.merge | Merge | layout | command | layout | group | **Merge** layers: the items of them move to one, and the others are gone. | - | layout | layers(json)! help="The layers to merge: at least one.",into(node-ref)? help="The layer the items go to: the first of them when it is not named." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.move | Move | layout | command | layout | arrows | **Move** a layer in the order of the layers. | - | layout | layer(node-ref)! help="The layer.",to(number)! help="The place it goes: the first is the frontmost." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.rename | Rename | layout | command | layout | pencil | **Rename** a layer. | - | layout | layer(node-ref)! help="The layer.",name(text)! help="Its new name." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.set | Set | layout | command | layout | pencil | **Set** the name and the colour of a layer. | - | layout | layer(node-ref)! help="The layer.",name(text)? help="Its new name.",color(text)? help="Its colour, as a name or a number; an empty colour clears it." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.show | Show | layout | command | layout | plus | **Show** a layer: what is on it is drawn again. | - | layout | layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.unlock | Unlock | layout | command | layout | lock | **Unlock** a layer: what is on it may be edited again. | - | layout | layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.layer.unused.delete | Delete | layout | command | layout | minus | **Delete** the layers of a document that have **nothing on them**. | - | layout | document(node-ref)! help="The document." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.links | Links | layout | command | layout | link | **Read** the links of a document. | - | layout | document(node-ref)! help="The document." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.liquid.set | Set | layout | command | layout | rect | **Say** which liquid rule a page or a spread follows. | - | layout | node(node-ref)! help="The page or the spread.",rule(text)! help="The liquid rule: one of the tree's rules, or an empty text to take the saying away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.add | Add | layout | command | layout | plus | Put a **page** in a spread. | - | layout | spread(node-ref)! help="The spread it goes in.",name(text)! help="What to call it.",width(number)? help="How wide it is.",height(number)? help="How high it is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.columns | Columns | layout | command | layout | rect | **Set** the columns of a page. | - | layout | page(node-ref)! help="The page.",count(number)! help="How many columns there are.",gutter(number)? help="The room between them. Without it, the columns have no gutter." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.delete | Delete | layout | command | layout | minus | **Delete** a page. | - | layout | page(node-ref)! help="The page." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.facing | Facing | layout | command | layout | page | **Read** the facing page of a page. | - | layout | page(node-ref)! help="The page." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.page.guide.move | Move | layout | command | layout | ruler | **Move** a guide on a page: the guide at a place among that page's guides. | - | layout | page(node-ref)! help="The page.",index(number)! help="The place of the guide among the page's guides: the first is 0.",position(number)! help="Where it stands now." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.guides | Guides | layout | command | layout | list | The **guides** of a page: what they are and where they stand. | - | layout | page(node-ref)! help="The page." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.page.insert | Insert | layout | command | layout | plus | **Insert** a page into a spread at a place among its pages. | - | layout | spread(node-ref)! help="The spread it goes in.",name(text)! help="What to call it.",index(number)? help="The place among the pages: from zero to the count of the pages.",width(number)? help="How wide it is.",height(number)? help="How high it is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.margin | Margin | layout | command | layout | rect | **Set** the margins of a page. | - | layout | page(node-ref)! help="The page.",top(number)? help="The room at the top of the page.",bottom(number)? help="The room at the bottom of the page.",left(number)? help="The room at the left of the page.",right(number)? help="The room at the right of the page." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.move | Move | layout | command | layout | arrows | **Move** a page to another place among the pages of its spread. | - | layout | page(node-ref)! help="The page.",to(number)! help="The place it goes: the first of the pages is 0." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.parent | Parent | layout | command | layout | page | **Give** a page a parent: the page it takes what it has not got of its own from. | - | layout | page(node-ref)! help="The page.",parent(node-ref)! help="The page it follows." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.parent.clear | Clear | layout | command | layout | page | Take the **parent** of a page away. | - | layout | page(node-ref)! help="The page." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.set | Set | layout | command | layout | rect | **Set** the size of a page. | - | layout | page(node-ref)! help="The page.",width(number)? help="How wide it is.",height(number)? help="How high it is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.page.side | Side | layout | command | layout | page | **Say** which side of its spread a page is on. | - | layout | page(node-ref)! help="The page.",side(text)! help="The side it is on: `single`, `left` or `right`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.parent.override.set | Set | layout | command | layout | rect | **Override** the inherited facts of a page: the margins and the columns it reads from its parent spread. | - | layout | page(node-ref)! help="The page.",top(number)? help="The room at the top of the page.",bottom(number)? help="The room at the bottom of the page.",left(number)? help="The room at the left of the page.",right(number)? help="The room at the right of the page.",columns(number)? help="How many columns there are.",gutter(number)? help="The room between the columns." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.parent.set | Set | layout | command | layout | page | **Give** a spread a parent spread: the spread whose pages it takes the facts it has not got of its own from. | - | layout | spread(node-ref)! help="The spread.",parent(node-ref)? help="The spread it follows; give none to take the parent away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.preference.set | Set | layout | command | layout | pencil | **Set** a preference of a document. | - | layout | document(node-ref)! help="The document.",name(text)! help="The preference's name: one of the tree's preferences.",value(json)! help="The preference's value: a flag is `true` or `false`, and a length is a number above zero in points." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.preflight.rule.add | Add | layout | command | layout | list | **Add** a preflight rule to a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call the rule.",check(text)! help="The check the rule runs: `alt_text`, `hidden`, `overflow` or `tag`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.rule.visibility.add | Add | layout | command | layout | eye | **Add** a visibility rule to a document. | - | layout | document(node-ref)! help="The document it goes in.",item(node-ref)! help="The item the rule is about.",holds(bool)! help="Whether the rule holds." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.ruler.set | Set | layout | command | layout | rect | **Set** the rulers of a document: the unit each axis measures in, and the origin the rulers measure from. | - | layout | document(node-ref)! help="The document.",horizontal(text)? help="The unit the horizontal ruler measures in: `points`, `picas`, `inches`, `millimetres` or `centimetres`.",vertical(text)? help="The unit the vertical ruler measures in.",origin(text)? help="What the rulers measure from: `spread`, `page` or `spine`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.section.add | Add | layout | command | layout | page | **Add** a section: a range of the document's pages with a number of its own. | - | layout | document(node-ref)! help="The document.",first(number)! help="The first page of the range, counted from one.",last(number)! help="The last page of the range, counted from one.",number(number)! help="The number the section carries." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.section.number.set | Set | layout | command | layout | pencil | **Set** the number a section carries. | - | layout | document(node-ref)! help="The document.",section(number)! help="The section, counted from one among the document's sections.",number(number)! help="The number the section carries." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.spread.add | Add | layout | command | layout | plus | Put a **spread** in a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.spread.duplicate | Duplicate | layout | command | layout | copy | **Duplicate** a spread: the copy holds copies of its pages and its items. | - | layout | spread(node-ref)! help="The spread to duplicate.",name(text)? help="What to call the copy; the original's name and \" (copy)\" when it is not given." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.spread.shuffle.set | Set | layout | command | layout | arrows | **Put** the pages of a spread in the order a rule gives. | - | layout | spread(node-ref)! help="The spread.",pages(json)! help="The order of its pages: a list of the spread's own pages." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.story.add | Add | layout | command | layout | plus | Put a **story** in a document: the text, stored once. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it.",text(text)! help="The text of the story." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.story.get | Get | layout | command | layout | list | **Read** a story: its text and how long it is. | - | layout | story(node-ref)! help="The story." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"layout.story.link | Link | layout | command | layout | link | **Link** a story to another story. | - | layout | story(node-ref)! help="The story.",parent(node-ref)! help="The story it takes its content from." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.story.set | Set | layout | command | layout | pencil | **Set** the text of a story. | - | layout | story(node-ref)! help="The story.",text(text)! help="Its text." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.story.unlink | Unlink | layout | command | layout | minus | **Unlink** a story. | - | layout | story(node-ref)! help="The story." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.story.update | Update | layout | command | layout | arrow | **Update** the links of the stories: a story takes the content of its parent again, and its own edits are replaced. | - | layout | story(node-ref)? help="The story, when it is not every link that is out of date." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.style.add | Add | layout | command | layout | plus | **Add** a style to a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it.",based_on(node-ref)? help="The style it is based on." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.style.fill | Fill | layout | command | layout | paint | **Fill** a style with a colour — or take the fill away. | - | layout | style(node-ref)! help="The style.",colour(text)? help="The colour of the fill." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.style.stroke | Stroke | layout | command | layout | paint | **Stroke** a style with a colour — or take the stroke away. | - | layout | style(node-ref)! help="The style.",colour(text)? help="The colour of the stroke.",weight(number)? help="The **weight** of the stroke, in points." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.swatch.add | Add | layout | command | layout | plus | **Add** a colour swatch to a document. | - | layout | document(node-ref)! help="The document it goes in.",name(text)! help="What to call it.",colour(text)! help="The colour of the swatch, as `#rrggbb`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.tag.apply | Apply | layout | command | layout | tag | **Apply** a tag to an item. | - | layout | item(node-ref)! help="The item the tag is applied to.",tag(text)! help="The tag, as a name." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.text.direction.set | Set | layout | command | layout | pencil | **Set** the direction a story's columns run in. | - | layout | story(node-ref)! help="The story.",direction(text)! help="The direction: `left_to_right` or `right_to_left`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.text.feature.set | Set | layout | command | layout | pencil | **Turn** an OpenType feature of the tree's font on or off for a range of text. | - | layout | story(node-ref)! help="The story the text is in.",start(number)! help="Where the text begins, counted in characters.",length(number)! help="How long the text is, counted in characters.",feature(text)! help="The feature's tag, one of the tags the font has.",on(bool)? help="Whether the feature is on; it is on when not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.text.kerning.set | Set | layout | command | layout | pencil | **Kern** the text of a range. | - | layout | story(node-ref)! help="The story the text is in.",start(number)! help="Where the text begins, counted in characters.",length(number)! help="How long the text is, counted in characters.",kerning(number)? help="The kerning in points, from minus a thousand to a thousand; no kerning takes the fact away." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.text.to.table | Table | layout | command | layout | list | **Convert** a text into a table. | - | layout | document(node-ref)! help="The document the table goes in.",name(text)! help="What to call the table.",text(text)! help="The text to convert: its lines are the rows and its tabs divide the cells." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.text.vertical.set | Set | layout | command | layout | pencil | **Write** a range of text vertically, or turn the vertical writing off. | - | layout | story(node-ref)! help="The story the text is in.",start(number)! help="Where the text begins, counted in characters.",length(number)! help="How long the text is, counted in characters.",vertical(bool)! help="Whether the text is written vertically." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"layout.view.zero.set | Set | layout | command | layout | rect | **Set** the zero point of a document's view. | - | layout | document(node-ref)! help="The document.",x(number)? help="The place of the zero point, in points right of the ruler origin.",y(number)? help="The place of the zero point, in points below the ruler origin.",reset(bool)? help="Put the zero point back at the origin.",locked(bool)? help="Whether the zero point is locked." | mutates=true | undoable=true | journal=true | example=false"##,
];

/// The commands of the layout battery, in the order of their ids.
fn the_battery() -> Vec<CommandSpec> {
    let ecosystem = craftkit_studio::ecosystem().expect("the ecosystem is not a mess");
    let mut commands: Vec<CommandSpec> =
        ecosystem.commands.all().iter().filter(|command| command.area == "layout").cloned().collect();
    commands.sort_by(|left, right| left.id.cmp(right.id));
    commands
}

/// One command, written down.
///
/// **Everything the registry carries that is data**: the id, the label, the
/// area, the capability, the layer, the icon, the documentation, the
/// chord, the menu path, the parameters — with each parameter's **help**,
/// its other spelling, its kind's own name and its unit — and the flags.
///
/// The `enabled` predicate is a **function**, and a function is not
/// something a snapshot can write down; the snapshot says everything else.
fn written(command: &CommandSpec) -> String {
    let params: Vec<String> = command
        .params
        .iter()
        .map(|param| {
            let mut text = format!(
                "{}({}){}",
                param.name,
                param.kind.json_name(),
                if param.required { "!" } else { "?" }
            );
            if !param.help.is_empty() {
                text.push_str(&format!(" help=\"{}\"", quoted(param.help)));
            }
            if let Some(alternative) = param.alternative {
                text.push_str(&format!(" or=\"{}\"", quoted(alternative)));
            }
            if let Some(type_name) = param.type_name {
                text.push_str(&format!(" type=\"{}\"", quoted(type_name)));
            }
            if let Some(unit) = param.unit {
                text.push_str(&format!(" unit=\"{}\"", quoted(unit)));
            }
            text
        })
        .collect();
    format!(
        "{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | mutates={} | undoable={} | journal={} | example={}",
        command.id,
        command.label,
        command.area,
        command.capability,
        command.layer,
        command.icon,
        command.doc,
        command.shortcut.unwrap_or("-"),
        command.menu.join("/"),
        params.join(","),
        command.mutates,
        command.undoable,
        command.journal,
        command.example
    )
}

/// A text, with its backslashes and its quotes escaped.
fn quoted(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The registry says what the snapshot says.
#[test]
fn the_registry_is_the_snapshot() {
    let commands = the_battery();
    assert!(!commands.is_empty(), "the battery has no commands");
    let found: Vec<String> = commands.iter().map(written).collect();
    if std::env::var("CRAFTKIT_DUMP").is_ok() {
        for line in &found {
            println!("    r##\"{line}\"##,");
        }
        return;
    }
    assert_eq!(found, EXPECTED, "the registry is not what it was");
}
