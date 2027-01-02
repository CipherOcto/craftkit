//! The **cad battery's registry**, pinned.
//!
//! # Why this test exists
//!
//! §862 converted this battery from one declaration per command to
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

#![cfg(feature = "cad")]

use craftkit_sdk::command::CommandSpec;

/// The commands of the cad battery, as the registry held them.
///
/// **The snapshot**: taken before the conversion, from the registry.
const EXPECTED: &[&str] = &[
    r##"cad.audit | Audit | cad | command | cad | list | **Audit** a drawing. | - | cad | drawing(node-ref)! help="The drawing." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.block.add | Add | cad | command | cad | plus | Put a **block** in a drawing. | - | cad | drawing(node-ref)! help="The drawing it goes in.",name(text)! help="The block's name." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.block.attribute.add | Add | cad | command | cad | pencil | Give a **block** an **attribute**. | - | cad | block(node-ref)! help="The block the attribute belongs to.",name(text)! help="The attribute's **name**.",value(text)! help="What the name is worth." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.block.attribute.list | List | cad | command | cad | list | **Read** the **attributes** of a block. | - | cad | block(node-ref)! help="The block." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.board.import | Import | cad | command | cad | plus | **Import** a KiCad board: the board the file holds. | - | cad | path(text)! help="The board file.",name(text)? help="What to call the board; without it, the file's stem." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.constraint.add | Add | cad | command | cad | link | **Add** a **constraint** to a drawing. | - | cad | first(node-ref)! help="The first entity.",second(node-ref)! help="The second entity.",kind(text)! help="The kind of constraint: `coincident`, `parallel`, `perpendicular`, `horizontal`, `vertical`, `tangent`, `concentric` or `equal`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.constraint.list | List | cad | command | cad | list | **Read** the **constraints** of a drawing. | - | cad | drawing(node-ref)! help="The drawing." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.dimension.add | Add | cad | command | cad | ruler | **Add** a dimension to a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",entity(node-ref)? help="The entity it **measures**. Only the **length** kind measures an entity; the other kinds measure the facts below.",kind(text)? help="What kind of dimension it is: **length**, **aligned**, **angular**, **radius** or **diameter**.",p1(json)? help="The first point of what it measures: the other end of an aligned dimension, the centre of a radius or a diameter, or the first arm of an angle.",p2(json)? help="The second point of what it measures: the far end of an aligned dimension, the point on the circle of a radius or a diameter, or the second arm of an angle.",vertex(json)? help="The **vertex** of an angle: the point the angle is at.",at(json)! help="Where it is written.",style(text)? help="The **style** it is written with: the name of a style in the drawing's library." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.dimension.style.add | Add | cad | command | cad | list | **Add** a **dimension style** to a drawing's library. | - | cad | drawing(node-ref)! help="The drawing whose library it goes in.",name(text)! help="The style's name.",decimals(number)? help="How many decimals the number has: at most six.",suffix(text)? help="What stands after the number." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.dimension.text | Text | cad | command | cad | pencil | **Say** what a dimension says of its own. | - | cad | dimension(node-ref)! help="The dimension.",text(text)! help="What it says. Without it the measurement shows." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.drawing.add | Add | cad | command | cad | plus | Put a **drawing** in the document. | - | cad | name(text)! help="What to call it." | mutates=true | undoable=true | journal=true | example=true"##,
    r##"cad.drawing.project | Project | cad | command | cad | plus | **Project** a body onto a **drawing**: the views the drawing names. | - | cad | body(node-ref)! help="The solid document whose body is projected.",name(text)! help="What to call the drawing.",views(json)! help="The views the drawing names: a list of `front`, `back`, `top`, `bottom`, `left` and `right`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.arc.add | Add | cad | command | cad | plus | Put an **arc** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",center(json)! help="Its centre.",radius(number)! help="Its radius: above nothing.",start(number)! help="The angle it starts at, in radians.",end(number)! help="The angle it ends at, in radians." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.array.polar | Polar | cad | command | cad | array | **Array** an entity **about a centre**: the items go round it. | - | cad | entity(node-ref)! help="The entity to array.",centre(json)! help="The centre of the array.",count(number)! help="How many items the array holds.",degrees(number)? help="The angle the array goes through, in degrees. A whole turn when it is not said.",rotate(bool)? help="Whether the copies are turned with the array.",block(node-ref)? help="The block the copies go in. The block of the entity itself when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.array.rectangular | Rectangular | cad | command | cad | array | **Array** an entity in a **grid**: the rows and the columns. | - | cad | entity(node-ref)! help="The entity to array.",rows(number)! help="How many rows.",columns(number)! help="How many columns.",row_spacing(number)! help="The distance between the rows.",column_spacing(number)! help="The distance between the columns.",block(node-ref)? help="The block the copies go in. The block of the entity itself when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.back | Back | cad | command | cad | arrows | **Send** an entity to the **back**. | - | cad | entity(node-ref)! help="The entity." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.backward | Backward | cad | command | cad | arrows | **Move** an entity **one step** towards the back. | - | cad | entity(node-ref)! help="The entity." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.chamfer | Chamfer | cad | command | cad | cut | **Break** a corner of a polyline with a **chamfer**. | - | cad | entity(node-ref)! help="The polyline.",corner(number)! help="The **corner**: the number of the vertex.",distance(number)! help="The distance of the cut from the corner: above nothing." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.circle.add | Add | cad | command | cad | plus | Put a **circle** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",center(json)! help="Its centre.",radius(number)! help="Its radius." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.copy | Copy | cad | command | cad | copy | **Copy** an entity. | - | cad | entity(node-ref)! help="The entity to copy.",name(text)! help="What to call the copy.",by(json)! help="The vector the copy is made **by**.",block(node-ref)? help="The block the copy goes in. The block of the entity itself when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.ellipse.add | Add | cad | command | cad | plus | Put an **ellipse** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",center(json)! help="Its centre.",major(json)! help="Its **major axis**: a vector from the centre to the end of the major axis.",ratio(number)! help="The **ratio** of the minor axis to the major one: above nothing and at most one.",start(number)? help="The angle the arc runs from. The whole ellipse when it is not said.",end(number)? help="The angle the arc runs to. The whole ellipse when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.extend | Extend | cad | command | cad | arrow | **Extend** an entity until it meets a cutting edge. | - | cad | entity(node-ref)! help="The entity to extend.",edges(json)! help="The **cutting edges**: the entities the extension stops at." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.fillet | Fillet | cad | command | cad | arc | **Round** a corner of a polyline with a **fillet**. | - | cad | entity(node-ref)! help="The polyline.",corner(number)! help="The **corner**: the number of the vertex.",radius(number)! help="The radius of the arc: above nothing." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.forward | Forward | cad | command | cad | arrows | **Move** an entity **one step** towards the front. | - | cad | entity(node-ref)! help="The entity." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.front | Front | cad | command | cad | arrows | **Bring** an entity to the **front**. | - | cad | entity(node-ref)! help="The entity." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.hatch.add | Add | cad | command | cad | plus | **Add** a **hatch** to a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",boundary(json)! help="The **boundary** it fills: `[{ \"x\": …, \"y\": … }, …]`.",pattern(text)! help="The **pattern** it is filled with: the name of an entry in the drawing's library." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.insert.add | Add | cad | command | cad | plus | Put an **insert** in a block: an instance of another block. | - | cad | block(node-ref)! help="The block the instance goes in.",name(text)! help="What to call it.",inserts(node-ref)! help="The block it inserts.",at(json)! help="Where it is put." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.layer | Layer | cad | command | cad | plus | Put an entity on a **layer**. | - | cad | entity(node-ref)! help="The entity.",layer(node-ref)! help="The layer." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.line.add | Add | cad | command | cad | plus | Put a **line** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",from(json)! help="Where it starts.",to(json)! help="Where it ends." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.list | List | cad | command | cad | list | **Read** the entities of a block, in the order they are drawn. | - | cad | block(node-ref)! help="The block." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.entity.mirror | Mirror | cad | command | cad | copy | **Mirror** an entity over a line. | - | cad | entity(node-ref)! help="The entity.",from(json)! help="A point on the line the entity is turned over.",to(json)! help="Another point on that line." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.move | Move | cad | command | cad | arrows | **Move** an entity by a vector. | - | cad | entity(node-ref)! help="The entity.",by(json)! help="The vector it moves by." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.multileader.add | Add | cad | command | cad | plus | **Add** a **multileader** to a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",at(json)! help="The place it **points at**.",heads(json)! help="The **heads** it carries: `[ { \"at\": …, \"text\": … }, … ]`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.offset | Offset | cad | command | cad | copy | **Offset** a curve by a distance. | - | cad | entity(node-ref)! help="The curve to offset.",distance(number)! help="How far the offset is: above nothing.",towards(json)! help="The **point** the offset goes towards.",name(text)? help="What to call the offset. The curve's own name and `offset` when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.polygon.add | Add | cad | command | cad | plus | Put a **polygon** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",points(json)? help="Its **vertices**: `[{ \"x\": …, \"y\": … }, …]`. When they are not given, the polygon is a **regular** one.",sides(number)? help="How many sides a regular polygon has.",center(json)? help="The center of a regular polygon.",radius(number)? help="The radius of a regular polygon.",angle(number)? help="Where the first vertex of a regular polygon is, in degrees.",inscribed(bool)? help="Whether the circle of a regular polygon goes through its **vertices** or through the middle of its sides." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.polyline.add | Add | cad | command | cad | plus | Put a **polyline** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",points(json)! help="Its **points**: `[{ \"x\": …, \"y\": … }, …]`.",closed(bool)? help="Whether the polyline is **closed**." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.rect.add | Add | cad | command | cad | plus | Put a **rectangle** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",from(json)! help="One of its **corners**.",to(json)! help="The **opposite** corner." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.remove | Remove | cad | command | cad | minus | **Take** an entity **away**. | - | cad | entity(node-ref)! help="The entity." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.rotate | Rotate | cad | command | cad | rotate | **Turn** an entity about a point. | - | cad | entity(node-ref)! help="The entity.",about(json)! help="The point it turns about.",degrees(number)! help="The angle, in degrees." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.scale | Scale | cad | command | cad | scale | **Scale** an entity about a point. | - | cad | entity(node-ref)! help="The entity.",about(json)! help="The point it scales about.",factor(number)? help="The factor when both axes scale alike: above nothing.",x(number)? help="The factor along x, when the axes scale by different amounts: above nothing.",y(number)? help="The factor along y, when the axes scale by different amounts: above nothing." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.spline.add | Add | cad | command | cad | plus | Put a **spline** in a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",control(json)! help="Its **control points**: `[{ \"x\": …, \"y\": … }, …]`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.text.add | Add | cad | command | cad | plus | **Add** a **text** to a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",text(text)? help="What it says, when it is one paragraph.",paragraphs(json)? help="The **paragraphs** it says: a list of paragraphs, and each one may be several lines.",at(json)! help="Where it is written.",height(number)? help="How big it is." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.trim | Trim | cad | command | cad | scissors | **Trim** an entity with a cutting edge. | - | cad | entity(node-ref)! help="The entity to trim.",at(json)! help="Where the caller picked on the entity.",edges(json)! help="The **cutting edges**: the entities the cut is made on." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.entity.vertex.move | Move | cad | command | cad | arrows | **Move** chosen **vertices** of lines and polylines by a vector. | - | cad | entities(json)! help="The lines and polylines whose vertices may move.",delta(json)! help="The vector the chosen vertices move by.",vertices(json)? help="The vertices to move: a list of `{entity, index}`, with the index numbered from nothing.",first(json)? help="The first corner of the window of vertices to move.",second(json)? help="The second corner of the window of vertices to move." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.export.dxf | Dxf | cad | command | cad | file | **Write** a drawing as a **DXF file**. | - | cad | path(text)! help="Where to write the file.",drawing(node-ref)! help="The drawing to write." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.export.pdf | Pdf | cad | command | cad | file | **Write** a drawing as a **PDF file**. | - | cad | path(text)! help="Where to write the file.",drawing(node-ref)! help="The drawing to write." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.export.svg | Svg | cad | command | cad | file | **Write** a drawing as an **SVG file**. | - | cad | path(text)! help="Where to write the file.",drawing(node-ref)! help="The drawing to write.",background(text)? help="The background of the picture: `white` (the default) draws a white page behind the drawing, and `transparent` leaves the page out.",true_size(bool)? help="Whether to write the picture at its **true size** in millimetres: the drawing is in millimetres, so the width and height are in `mm` with no margin, for a cutter." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.group.add | Add | cad | command | cad | group | **Make** a **group** of entities. | - | cad | name(text)! help="What to call the group.",block(node-ref)! help="The block the group stands in.",members(json)! help="The entities that are members of the group." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.group.list | List | cad | command | cad | list | **Read** the **groups** of a drawing. | - | cad | drawing(node-ref)! help="The drawing." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.group.move | Move | cad | command | cad | move | **Move** the **members** of a group. | - | cad | group(node-ref)! help="The group.",by(json)! help="The vector the members go by." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.import.dxf | Dxf | cad | command | cad | file | **Read** a DXF file and make the **drawing** it names. | - | cad | path(text)! help="The file to read.",name(text)? help="What to call the drawing." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.import.svg | Svg | cad | command | cad | file | **Read** an SVG file and make the **drawing** it names. | - | cad | path(text)! help="The file to read.",name(text)? help="What to call the drawing." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.add | Add | cad | command | cad | plus | Put a **layer** in a drawing. | - | cad | drawing(node-ref)! help="The drawing it goes in.",name(text)! help="The layer's name.",color(text)? help="Its colour, as an index or a name.",fill(text)? help="The colour it is drawn in, as `#rrggbb`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.color | Color | cad | command | cad | paint | **Set** the **colour** of a layer. | - | cad | layer(node-ref)! help="The layer.",color(text)! help="The colour: an index or a name." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.fill | Fill | cad | command | cad | paint | **Set** the colour a layer is **drawn in**, as `#rrggbb`. | - | cad | layer(node-ref)! help="The layer.",fill(text)! help="The colour it is drawn in, as `#rrggbb`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.freeze | Freeze | cad | command | cad | snow | **Freeze** a layer, or **unfreeze** it. | - | cad | layer(node-ref)! help="The layer.",on(bool)! help="Whether the layer is frozen." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.linetype | Linetype | cad | command | cad | line | **Set** the **line type** of a layer. | - | cad | layer(node-ref)! help="The layer.",linetype(text)! help="The line type: `Continuous`, `Dashed`, `Center` and so on." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.lineweight | Lineweight | cad | command | cad | weight | **Set** the **line weight** of a layer, in millimetres. | - | cad | layer(node-ref)! help="The layer.",mm(number)! help="The line weight, in millimetres." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.list | List | cad | command | cad | list | **Read** the layers of a drawing. | - | cad | drawing(node-ref)! help="The drawing." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.layer.lock | Lock | cad | command | cad | lock | **Lock** a layer, or **unlock** it. | - | cad | layer(node-ref)! help="The layer.",on(bool)! help="Whether the layer is locked." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.layer.on | On | cad | command | cad | check | **Turn** a layer **on**, or **off**. | - | cad | layer(node-ref)! help="The layer.",on(bool)! help="Whether the layer is on." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.linetype.list | List | cad | command | cad | line | **Read** the line types of this tree. | - | cad |  | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.angle | Angle | cad | command | cad | rotate | The **angle** at a point, between two directions. | - | cad | vertex(json)! help="The point the angle is at.",first(json)! help="The first direction: the point it points at.",second(json)! help="The second direction: the point it points at." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.area | Area | cad | command | cad | rect | The **area** an entity encloses. | - | cad | entity(node-ref)! help="The entity." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.length | Length | cad | command | cad | ruler | The **length** of an entity's path. | - | cad | entity(node-ref)! help="The entity." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.massprop | Massprop | cad | command | cad | ruler | The **analytical mass properties** of a region. | - | cad | region(node-ref)! help="The region." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.parallel | Parallel | cad | command | cad | ruler | Whether two lines are **parallel**, and how far from it they are. | - | cad | first(node-ref)! help="The first line.",second(node-ref)! help="The second line.",tolerance(number)? help="How much offset counts as parallel, in the drawing's units; the rounding of the coordinates when it is not said." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.path.area | Area | cad | command | cad | polygon | The **area** a closed path encloses. | - | cad | points(json)! help="The points of the path: the last one is the first one again." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.path.distance | Distance | cad | command | cad | ruler | The **distance** between two points. | - | cad | points(json)! help="The points of the path: two of them." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.path.perimeter | Perimeter | cad | command | cad | line | The **perimeter** of a closed path. | - | cad | points(json)! help="The points of the path: the last one is the first one again." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.measure.radius | Radius | cad | command | cad | circle | The **radius** of an entity. | - | cad | entity(node-ref)! help="The entity." | mutates=false | undoable=false | journal=true | example=false"##,
    r##"cad.pattern.add | Add | cad | command | cad | list | **Add** a **pattern** to a drawing's library. | - | cad | drawing(node-ref)! help="The drawing whose library it goes in.",name(text)! help="The pattern's name.",angle(number)! help="The angle its lines run at, in degrees.",spacing(number)! help="The distance between its lines: above nothing." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.region.add | Add | cad | command | cad | polygon | **Add** a **region** to a block. | - | cad | block(node-ref)! help="The block it goes in.",name(text)! help="What to call it.",points(json)! help="Its **points**: `[{ \"x\": …, \"y\": … }, …]`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.region.boolean | Boolean | cad | command | cad | merge | **Combine** two regions, and the result is a region. | - | cad | block(node-ref)! help="The block the result goes in.",name(text)! help="What to call the result.",first(node-ref)! help="The first region.",second(node-ref)! help="The second region.",kind(text)! help="The kind of combination: `union`, `intersect` or `difference`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.add | Add | cad | command | cad | table | **Add** a **table** to a block. | - | cad | block(node-ref)! help="The block the table stands in.",name(text)! help="What to call it.",at(json)! help="Where its first corner is.",rows(number)! help="How many rows it has.",columns(number)! help="How many columns it has." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.delete.column | Column | cad | command | cad | trash | **Delete** a **column** of a table. | - | cad | table(node-ref)! help="The table the column is in.",column(number)! help="The column that goes." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.delete.row | Row | cad | command | cad | trash | **Delete** a **row** of a table. | - | cad | table(node-ref)! help="The table the row is in.",row(number)! help="The row that goes." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.insert.column | Column | cad | command | cad | plus | **Insert** a **column** into a table. | - | cad | table(node-ref)! help="The table the column goes in.",column(number)? help="The column it goes before. It goes at the end when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.insert.row | Row | cad | command | cad | plus | **Insert** a **row** into a table. | - | cad | table(node-ref)! help="The table the row goes in.",row(number)? help="The row it goes before. It goes at the end when it is not said." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.merge | Merge | cad | command | cad | merge | **Merge** the cells of a table into one. | - | cad | table(node-ref)! help="The table the cells are in.",row(number)! help="The row of the first cell.",column(number)! help="The column of the first cell.",rows(number)! help="How many rows the merge covers.",columns(number)! help="How many columns the merge covers." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.set | Set | cad | command | cad | text | **Write** the **text** of a cell. | - | cad | table(node-ref)! help="The table the cell is in.",row(number)! help="The row of the cell.",column(number)! help="The column of the cell.",text(text)! help="The text of the cell." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.table.unmerge | Unmerge | cad | command | cad | unmerge | **Unmerge** the cells of a table. | - | cad | table(node-ref)! help="The table the cells are in.",row(number)! help="The row of the cell.",column(number)! help="The column of the cell." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.text.case | Case | cad | command | cad | pencil | **Change** the **case** of the texts of a block. | - | cad | block(node-ref)! help="The block whose texts are re-cased.",case(text)! help="The case: `sentence`, `lower`, `upper`, `title` or `toggle`." | mutates=true | undoable=true | journal=true | example=false"##,
    r##"cad.text.number | Number | cad | command | cad | list | **Number** the texts of a block in a sequence. | - | cad | block(node-ref)! help="The block whose texts are numbered.",sort(text)? help="The order: `select` (the block's order, the default), `x` (left to right) or `y` (top to bottom).",start(json)? help="The first number: a number, or a text to keep its zeros (`\"01\"`).",increment(json)? help="The step between numbers: a number, or a text.",place(text)? help="Where the number goes: `prefix` (the default), `suffix`, `overwrite` or `find`.",find(text)? help="The text the number takes the place of, for `find`.",separator(text)? help="What stands between the number and the text, for `prefix` and `suffix`: a space by default." | mutates=true | undoable=true | journal=true | example=false"##,
];

/// The commands of the cad battery, in the order of their ids.
fn the_battery() -> Vec<CommandSpec> {
    let ecosystem = craftkit_studio::ecosystem().expect("the ecosystem is not a mess");
    let mut commands: Vec<CommandSpec> =
        ecosystem.commands.all().iter().filter(|command| command.area == "cad").cloned().collect();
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
