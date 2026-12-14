//! `craftkit-plugin-grid` — the document model of a **spreadsheet**.
//!
//! # What is ported
//!
//! A spreadsheet is the hardest thing in the family to put in a kit,
//! because it is not a tree and its graph is not a graph of things:
//!
//! - a **workbook** of **sheets**;
//! - a sheet's **cells**, which are far too many to be nodes: a sheet
//!   with a million cells is not a tree with a million nodes;
//! - a **formula** in a cell, which reads **areas** of cells rather than
//!   cells: `SUM(A1:B4)` reads sixteen cells and one range;
//! - the **value** of a formula cell, which the application computes and
//!   **stores** beside the formula.
//! - the **functions** a formula may call: `SUM`, `AVERAGE`, `MIN`,
//!   `MAX`, `COUNT`, `COUNTA`, `TEXT` and `SUBTOTAL`.
//!
//! And a formula may ask about the **shape** of a set of numbers — the
//! middle, the most frequent, the spread, the order statistics and the
//! place of a number in a list (the module `statistics`).
//!
//! And a formula may do **arithmetic**: round a number, cut it, take
//! the rest of a division, take its root, raise it to a power, and
//! find the next whole number that is even or odd — with the tree's
//! own careful rules (the module `arithmetic`).
//!
//! And a formula may round a number up or down to a **multiple** of
//! another one — the tree's five, and the **mode** that says what a
//! negative number does (the module `arithmetic`).
//!
//! And a formula may ask about an **angle**: its sine and its cosine,
//! its tangent and their inverses, the hyperbolic ones and the turn of
//! an angle from degrees to radians (the module `trigonometry`).
//!
//! And a formula may ask what a sum of money is worth now and later:
//! the payment of a loan, its present and future worth, the rate that
//! makes it work out, the interest of one payment and the rate a sum
//! grows at — with the tree's own rules (the module `finance`).
//!
//! And a formula may ask what a thing that wears out is worth now, a
//! period at a time: the straight line, the sum of the years, the
//! declining balance and the double of it — and a thing bought on a
//! day, which wears out from that day (the module `depreciation`).
//!
//! And a formula may ask the **price** of a security that is sold at a
//! discount and redeemed at its value — the discount, the price, the
//! yield, the interest and the bill (the module `securities`).
//!
//! And a formula may ask the **measure** of a thing: a number in
//! another unit, with the tree's units and its prefixes (the module
//! `units`).
//!
//! And a formula may ask the **deviations** of a set, its **means**,
//! its **skew**, its **ranks** and its **percentiles** — the tree's two
//! ways of each (the module `statistics`).
//!
//! And a formula may ask about **two sets** of numbers at once: the
//! sums of their squares, the difference of the squares and the
//! squares of the differences (the module `statistics`).
//!
//! And a formula may gather a set of numbers in a way that **counts
//! the text as a zero** and the booleans as one or zero — the tree's
//! seven `A` functions (the module `statistics`).
//!
//! And a formula may ask the **words** of a number and the **letters**
//! of a text: Roman numerals, another base, a character and its code,
//! a text written for a URL, and an amount written in Thai words (the
//! module `words`).
//!
//! And a formula may ask for the **value of a text**: a text that
//! holds a number, a date or a time — with the tree's careful rules
//! about signs, currencies, separators and parentheses (the module
//! `textvalue`).
//!
//! And a formula may write a number as **text** — with its decimals
//! and its separators, and the sign of the money in parentheses — and
//! it may read a text as a number with the **separators of the
//! text's own** (the modules `texts` and `textvalue`).
//!
//! And a formula may ask about the **cash flows** of a plan: the rate
//! at which a series of payments is worth nothing, with dates or
//! without them, what a sum grows to through a schedule, the
//! interest and the principal of a run of payments, and what a series
//! of payments is worth **today** (the module `cashflows`).
//!
//! And a formula may ask the **shape** of a distribution: the normal,
//! the gamma, the error function, Student's t, the chi-square, the F,
//! the binomial, the Poisson, the exponential, the Weibull, the
//! lognormal and the beta (the module `distributions`, and the
//! maths of the module `special`).
//!
//! And a formula may ask the **other names** of the tree's functions —
//! the old name of the upper tail of the chi-square, the old name of
//! the inverse of the binomial — and it may ask for the **negative
//! binomial** and the **range** of the binomial (the module
//! `distributions`).
//!
//! And a formula may ask how two sets of numbers **move together**:
//! the correlation, the slope of the line, where it crosses the axis,
//! its error and its prediction (the module `regression`).
//!
//! And a formula may ask about the **truth** of things and may choose
//! between them: `AND`, `OR`, `XOR`, `NOT`, `IFS`, `IFERROR`, `IFNA`,
//! `SWITCH` and `CHOOSE` (the module `logic`).
//!
//! And a formula may ask what a **value** is: whether it is a number
//! or text or an error, whether it is even or odd, and what kind of a
//! value it is (the module `information`).
//!
//! And a formula may ask about a number in another **base** — two,
//! eight and sixteen — or about the **bits** of a number (the module
//! `engineering`).
//!
//! And a formula may ask about the **complex numbers**: a pair of
//! numbers, written as text and read back from text, with the tree's
//! twenty-five functions of them (the module `complex`).
//!
//! And a formula may ask how many ways there are to **choose**: the
//! factorial, the combinations with and without repetition, the
//! permutations and the multinomial (the module `combinations`).
//!
//! And a formula may ask about a bond whose first or last coupon
//! period is **not a whole one** — the price and the yield of it (the
//! module `bonds`).
//!
//! And a formula may ask what interest a bond has **earned** between
//! two dates — over a year fraction, or over the coupon periods it
//! has been through (the module `bonds`).
//!
//! And a formula may ask about a **bond**: the days around its coupon
//! period, the price of it, the yield, the duration and the price of
//! one that is paid out (the module `bonds`). The **days** between two
//! dates — the tree's five bases — are the module `daycounts`, and the
//! securities and the bonds share them.
//!
//! And a formula may **choose**: `IF` takes a condition and the two
//! values it chooses between, and only the branch that is taken is
//! computed (the module `formula`).
//!
//! And a formula may **count** what meets a condition: `COUNTIF` and
//! `SUMIF` take a range of cells and a condition, and the condition is
//! a value — a text condition is a condition written out, with the
//! tree's wildcards in it (the module `criteria`).
//!
//! And a formula may **count with more than one condition**:
//! `COUNTIFS`, `SUMIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS` take a
//! range of values and any number of ranges of conditions, and they
//! gather the cells that meet **every** condition; `AVERAGEIF` takes
//! one condition and averages what meets it (the module `aggregates`).
//!
//! And a formula may speak of a **table**: a database of records and a
//! table of criteria, and the field it aggregates — `DSUM`,
//! `DAVERAGE`, `DCOUNT`, `DCOUNTA`, `DGET`, `DMAX`, `DMIN`,
//! `DPRODUCT`, `DVAR`, `DVARP`, `DSTDEV` and `DSTDEVP` (the module
//! `database`).
//!
//! And a formula may **name a column of a table**: `Orders[amount]` names
//! the column `amount` of the table `Orders`, and `[@amount]` names the
//! column of the table the cell is in. The reference is **derived**: it is
//! worked out into the range of cells it names every time the formula is
//! worked out, and so it is always the table as it is now (the module
//! `formula`).
//!
//! And a formula may **test a hypothesis**: a t-test, a chi-square
//! test, an F-test and a z-test — the questions two sets of numbers
//! ask of each other — and may ask how wide the **confidence** of a
//! mean is (the module `hypotheses`).
//!
//! And a sheet may be **searched**: the cells whose text holds what
//! was looked for, with the tree's wildcards and the tree's rule about
//! the case (the module `finding`).
//!
//! And a cell may carry a **note**: a piece of text that says
//! something about the cell and is not the cell's value. The note
//! belongs to the sheet and names the cell, as the tree's comment
//! does (the module `notes`).
//!
//! And a cell may carry a **link**: a target that something else may
//! open, and whether the target is inside this workbook is derived
//! (the module `links`).
//!
//! And a formula may **shape** a text: take a part of it, count it,
//! fold it or clean it — `LEFT`, `RIGHT`, `MID`, `LEN`, `TRIM`,
//! `UPPER`, `LOWER` and `PROPER` (the module `texts`).
//!
//! And a formula may take the text **before a mark** and the text
//! **after** it — with the tree's instance, its match mode and its
//! match end (the module `texts`).
//!
//! And a formula may give back a **table** of values — the tree's
//! twenty-eight array functions — and a formula here is a value and
//! not a table, and so each of them is refused with the reason (the
//! module `arrays`).
//!
//! And a formula may ask for the **determinant** of a square of
//! numbers — the one function of a matrix that gives back a number
//! (the module `matrices`).
//!
//! And a formula may **find** a value in a range — `MATCH`, `VLOOKUP`
//! and `INDEX` — and the search is the tree's: the exact match is the
//! answer, and when there is none the answer is the largest value that
//! is not greater than the needle. And it may ask for the **shape** of
//! a range — how many rows it has and how many columns (the module
//! `lookups`).
//!
//! And a formula may **find a value across** a table — `HLOOKUP` —
//! and it may look a value up in a **vector**: the tree's `LOOKUP` has
//! the same approximate search (the module `lookups`).
//!
//! And a formula may **find a value the tree's way** — `XLOOKUP` gives
//! the value at the place of the needle, and `XMATCH` gives the place
//! — and the **match mode** is how a value may meet the needle: the
//! same value, the largest below it, the smallest above it, or the
//! same text with the wildcards in it (the module `lookups`).
//!
//! And a formula may **make a date** and take it apart — `DATE`,
//! `YEAR`, `MONTH` and `DAY` — in the date system of the workbook,
//! and may ask for the **week** of a day in its year (the module
//! `datetimes`).
//!
//! And a formula may ask how far apart two dates are — the **days**
//! under the year of three hundred and sixty days, and the **time**
//! between them in the unit that is asked for — and it may ask the
//! **fraction of a year** two dates make and which days are the
//! **working days** (the module `datetimes`).
//!
//! And a range may be **sorted**: the rows of it are put in order by
//! the values of one of its columns, and what a row holds travels
//! with it — the format, the style, the formula with its relative
//! references, the note and the link (the module `sorting`).
//!
//! And a sheet may be **protected**: then its cells are locked and
//! the sorting, the filtering and the formatting are the ones the
//! protection says (the module `protection`).
//!
//! And a workbook may carry **names**: a word that stands for a range of
//! cells, and a formula may use the word where it would use the range
//! (the module `names`).
//!
//! And a name may be **read**: the range it stands for and the values
//! of the cells of it, and the values are derived (the module
//! `namereading`).
//!
//! And a **sheet** may be read whole: its name, its used range, its
//! view, its zoom, the rows and columns that are hidden, its
//! protection and the calendar it counts its dates in (the module
//! `sheetreading`).
//!
//! And a **workbook** may be read whole: its sheets, its names, its
//! styles, its lists of words and its calendar (the module
//! `workbookreading`).
//!
//! And a sheet may carry **merges**: a range of cells that is one cell,
//! whose value is the value of the cell at the top left (the module
//! `merges`).
//!
//! And a sheet's rows have a **height** and its columns have a
//! **width** (the module `sizes`).
//!
//! And a row and a column may be **hidden** (the module `hiding`).
//!
//! And a sheet may carry a **filter**: a column and a criterion, and
//! the rows the filter hides are derived from it (the module
//! `filters`).
//!
//! And a sheet may carry **conditional formats**: a range, a criterion
//! and a format, and the cells that match are written with it (the
//! module `conditional`).
//!
//! # The mapping
//!
//! | the application | v2 |
//! |---|---|
//! | a workbook | a **node** of the kind `grid.workbook` |
//! | a sheet | a **node** of the kind `grid.sheet` |
//! | the cells | the sheet's **payload**: a sparse map |
//! | a formula | the cell's **payload**: the formula's text |
//! | a cell's value | **derived**: the evaluator computes it |
//! | the dependency graph | the sheet's **payload**, and the plugin's business |
//!
//! And a **range** may be **filled** from a cell or from a range of
//! cells: the tree's AutoFill, in its four modes — `copy`, `series`,
//! `extend` and `alternate` — which differ in what they do with a lone
//! number, with the tree's rule that the target holds the source at a
//! corner (the module `fill`).
//!
//! And a fill of a **formula** copies the formula and **shifts** its
//! references — the tree's `shift_relative`, and the tree's `$`: an
//! anchored reference does not move (the module `formula`).
//!
//! And a cell may carry a **number format**, and the **text** it shows
//! is derived from its value and that format: a format is the cell's
//! own, where the tree's format is a style and a style is shared (the
//! module `format`).
//!
//! And a format may be given by its **code** or by its **name**: the
//! tree's ribbon names its formats, and a name here says a code of
//! this tree — the names this tree does not write are refused with the
//! reason (the module `formatnames`).
//!
//! And a **style** is a named format of the workbook, and it is
//! **shared**: a cell may name a style, and a hundred cells that name
//! one style carry one format — and changing the style changes every
//! cell that names it, because the format of a cell is **derived**
//! (the module `styles`).
//!
//! And a cell may hold a **date**, which is a **number** and a
//! **format**: the number says how many days have passed and the
//! format says that the number is a date. The tree's calendar is here,
//! and it has the day in it that never happened (the module `dates`).
//!
//! And a column may be **flash filled**: the rows that are filled are
//! the **examples**, and what the examples say is a **program** —
//! literals, tokens of the source and the first letter of a token —
//! that is then run on the rows that are empty (the module `flash`).
//!
//! And a workbook may carry **lists of your own** — the words a fill
//! steps through — and the tree's own lists are the days of the week,
//! the months and the quarters (the module `fill`).
//!
//! And a workbook says which **calendar** its serials are counted in:
//! the 1900 system, with the day in it that never happened, or the
//! 1904 system, without one. The system is a fact of the **workbook**,
//! and every date in every sheet of it is read in that calendar (the
//! module `dates`).
//!
//! And a cell may hold a **time**, which is a **fraction of a day**
//! and a **format**: the number says how much of the day has gone and
//! the format says that the number is a time and how it is written.
//! The tree's clock shapes and its elapsed shapes are both here (the
//! modules `dates` and `format`).
//!
//! And a sheet has a **view** of its own: whether the gridlines and
//! the headings are drawn, whether the zeros are shown, whether the
//! sheet runs right to left, and how far it is zoomed — and it may
//! have **frozen panes**, the rows above a cell and the columns to its
//! left. The tree keeps these with the sheet and saves them with the
//! file, and the tree's freeze is the cell's own: freezing at `B2`
//! freezes the row above it and the column to its left, and freezing
//! at `A1` freezes nothing (the module `view`).
//!
//! And a sheet may be **hidden**, and its tab may be **coloured**: a
//! workbook must keep one visible sheet — the tree's rule, and a
//! workbook with no sheet to look at is not a workbook — and the
//! colour is a hex colour and not a name (the module `tabs`).
//!
//! And a range of cells may carry a **validation rule**: what may be
//! typed into it — a whole number, a decimal, a word from a list, a
//! date, a time, a length of text — with an operator and the
//! formulas that go with it. A rule is **written for the first cell**
//! of its range, and the relative references in it move with the cell
//! (the module `validation`).
//!
//! # The three things the port found
//!
//! - **A grid is not a tree, and the cells are in the payload.** A cell
//!   is not a node: a sheet has too many of them, and they have no
//!   children and no relations. So the sheet carries them, and the
//!   **payload is where the size is** — which is a thing a kit must be
//!   able to say out loud, because a document with a huge payload is a
//!   different kind of document from one with a huge tree.
//! - **A precedent is an area, not a thing.** The graph of a
//!   spreadsheet is a graph of **areas**: a formula reads a *range* of
//!   cells, and "what depends on this cell" is a question about areas.
//!   A kit whose relations are between nodes cannot hold that graph in
//!   its relations, so the graph lives in the payload and the plugin
//!   owns it — the same bargain the compositing battery made with its
//!   paths.
//! - **The value of a formula is derived, and the application stores
//!   it.** The application keeps the cached result beside the formula,
//!   because a spreadsheet shows numbers and must show them at once.
//!   Here the cell keeps **only** the formula, and the evaluator
//!   computes the value every time — so a cell's value cannot be wrong,
//!   because it is never written down. The price is that every value is
//!   computed every time, and the price is paid knowingly.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]
// The **outcome** of the import of a workbook holds a key for every
// thing it read, and the macro that writes it nests as it goes — so
// the recursion is given room to nest.
#![recursion_limit = "256"]

mod advancedfilter;
mod aggregates;
mod align;
mod analysis;
mod arithmetic;
pub mod arrays;
mod autofit;
mod bessels;
mod bonds;
mod borders;
mod cashflows;
mod cellinserting;
mod cellread;
mod charts;
mod checkboxes;
mod clearing;
mod clipboard;
mod colours;
mod columndeleting;
mod columninserting;
mod columnmoving;
mod combinations;
mod comments;
mod complex;
mod conditional;
mod consolidating;
mod controls;
mod criteria;
mod database;
mod datatable;
mod dates;
mod datetimes;
mod daycounts;
mod deleting;
mod depreciation;
mod distributions;
mod duplicates;
mod engineering;
mod equation;
mod errors;
mod ets;
mod exporting;
mod fill;
mod filters;
mod finance;
mod finding;
mod findspecial;
mod flash;
mod font;
mod forecast;
mod format;
mod formatdecimals;
mod formatnames;
mod formula;
mod formulavalues;
mod fractions;
mod goals;
mod headers;
mod hiding;
mod host;
mod htmlexport;
mod hypotheses;
mod importing;
mod information;
mod inserting;
pub mod inventory;
mod links;
mod logic;
mod lookcopy;
mod lookups;
mod macros;
mod marks;
mod matrices;
mod merges;
mod moving;
mod namereading;
mod names;
mod notes;
mod odds;
mod ods;
mod outline;
pub mod outside;
mod pdfexport;
mod phonetic;
mod pictures;
mod pivotfields;
mod pivots;
mod printing;
mod protection;
mod python;
pub mod query;
mod reading;
pub mod refused;
mod regions;
mod regression;
mod removal;
mod replacing;
mod review;
mod scaling;
mod scenarios;
mod sections;
mod securities;
mod sheetnames;
mod sheetreading;
mod sizes;
mod slicers;
mod solver;
mod sorting;
mod sparklines;
mod special;
mod spelling;
mod statistics;
mod storedtext;
mod styles;
mod subtotals;
mod sums;
mod tables;
mod tabs;
mod tabsorder;
mod textcolumns;
mod texts;
mod textsection;
mod textvalue;
mod textwidths;
mod trace;
mod trendlines;
mod trigonometry;
mod units;
mod validation;
mod view;
mod views;
mod whatifs;
mod words;
mod workbookreading;
mod xls;
mod xlsb;
mod xlsximport;

use craftkit_derive::{Evaluator, Layer, NodeKind, Panel, commands};
use craftkit_sdk::serde_json::{self, Value as Json, json};
use craftkit_sdk::{
    Bool, Document, EngineError, Node, NodeRef, Number, Outcome, Plan, PlanItem, Session, Text,
};

/// The most bytes of a picture's **head** that are read to measure it.
///
/// The header is at the front of the file, and a megabyte of it is more
/// than any picture needs.
///
/// The reader says when it **stopped** at this bound: the answer carries
/// `head_truncated`, and a refusal names the bound.
pub const MAX_GRID_HEAD_BYTES: u64 = 1024 * 1024;

/// The most **cells** the **source** of a list is read for.
///
/// A list may be a range of cells, and a range of a sheet is a million
/// rows: the cells of it are read until this bound and no further, and
/// the answer says that it stopped there.
pub const MAX_LIST_CELLS: usize = 100_000;

/// The most **entries** a searched list gives back.
///
/// The list of a rule may hold more entries than a door can show, and
/// the answer says that there may be more.
pub const MAX_LIST_MATCHES: usize = 1_000;

pub use advancedfilter::GridFilterAdvanced;
pub use align::GridCellAlign;
pub use autofit::{GridColumnAutofit, GridRowAutofit};
pub use borders::{GridCellBorderClear, GridCellBorderGet, GridCellBorderSet};
pub use cellinserting::GridCellDelete;
pub use cellinserting::GridCellInsert;
pub use cellread::GridCellGet;
pub use charts::{GridChartAdd, GridChartElement, GridChartRead, GridChartRemove, GridChartSet};
pub use checkboxes::{GridCellCheckboxSet, GridCellCheckboxToggle};
pub use clearing::{GridCellClearContents, GridCellClearFormat};
pub use clipboard::GridRangeCopy;
pub use clipboard::GridRangeCut;
pub use clipboard::GridRangePaste;
pub use colours::{GridCellFill, GridCellFontColour};
pub use columndeleting::GridColumnDelete;
pub use columninserting::GridColumnInsert;
pub use columnmoving::GridColumnMove;
pub use comments::{
    GridCellCommentDelete, GridCellCommentGet, GridCellCommentReply, GridCellCommentResolve,
    GridCellCommentSet,
};
pub use conditional::{GridConditionalCheck, GridConditionalClear, GridConditionalSet};
pub use controls::MAX_CONTROL_VALUE;
pub use criteria::Condition;
pub use deleting::GridRowDelete;
pub use duplicates::GridDuplicatesRemove;
pub use errors::GridErrors;
pub use exporting::GridExportCsv;
use fill::GridRangeFill;
pub use filters::{GridFilterClear, GridFilterGroupsSet, GridFilterRows, GridFilterSet};
pub use finding::GridFind;
use flash::GridFlashFill;
pub use font::{GridCellFont, GridCellFontBold, GridCellFontItalic, GridCellFontStrike};
use format::{DateStyle, Format, TimeStyle};
pub use formatdecimals::GridCellFormatDecimals;
use formula::{Book, Cell, CellRef, Cells, Value};
pub use formulavalues::GridFormulaValues;
pub use goals::{GridGoal, GridGoalScan};
pub use headers::{GridPrintFooter, GridPrintHeader};
pub use hiding::{GridColumnHide, GridColumnShow, GridRowHide, GridRowShow};
pub use importing::{GridImportCsv, GridImportJson};
pub use inserting::GridRowInsert;
pub use links::{GridCellLinkDelete, GridCellLinkGet, GridCellLinkSet};
pub use macros::{MAX_MACRO_NAME, MAX_MACRO_STEPS};
pub use marks::{GridPrintGridlines, GridPrintHeadings};
pub use merges::{GridMergeClear, GridMergeSet};
pub use namereading::GridNameGet;
pub use names::{GridNameDelete, GridNameSet};
pub use notes::{GridCellNoteDelete, GridCellNoteGet, GridCellNoteSet};
pub use ods::GridImportOds;
pub use outline::{
    GridColumnGroup, GridColumnGroups, GridColumnUngroup, GridRowGroup, GridRowGroups, GridRowUngroup,
    GridSheetSummary,
};
pub use pictures::{GridPictureRead, GridPictureRemove, GridPictureSet};
pub use pivotfields::GridPivotFields;
pub use pivots::{GridPivotCreate, GridPivotRead, GridPivotRemove};
pub use pivots::{
    GridPivotFilter, GridPivotGrandtotals, GridPivotGroup, GridPivotShowas, GridPivotSort, GridPivotSubtotals,
};
pub use printing::{
    GridPrintArea, GridPrintBreak, GridPrintMargins, GridPrintOrientation, GridPrintPages, GridPrintPaper,
    GridPrintRead, GridPrintTitles,
};
pub use protection::{
    GridCellLock, GridSheetEditRead, GridSheetEditSet, GridSheetProtect, GridSheetUnprotect,
};
pub use python::MAX_PYTHON_CHARS;
pub use query::{MAX_QUERY_BYTES, MAX_QUERY_NAME};
pub use reading::GridRangeRead;
pub use removal::GridSheetRemove;
pub use replacing::GridReplace;
pub use scaling::{GridPrintFit, GridPrintScale};
pub use scenarios::{
    GridScenarioAdd, GridScenarioDelete, GridScenarioList, GridScenarioShow, GridScenarioSummary,
    ScenarioKind,
};
pub use sheetnames::GridSheetRename;
pub use sheetreading::GridSheetGet;
pub use sizes::{GridColumnWidth, GridRowHeight};
pub use slicers::{GridSlicerAdd, GridSlicerClear, GridSlicerRead, GridSlicerRemove, GridSlicerToggle};
pub use solver::GridSolverSolve;
pub use sorting::GridSort;
pub use sparklines::{GridSparklineRead, GridSparklineRemove, GridSparklineSet};
pub use storedtext::{GridNumbersConvert, GridNumbersStoredAsText};
pub use styles::{
    GridCellStyle, GridStyleAdd, GridStyleAlign, GridStyleFont, GridStyleLock, GridStyleRemove, GridStyleSet,
};
pub use subtotals::GridDataSubtotal;
pub use tables::{
    GridTableCreate, GridTableFields, GridTableLabel, GridTableRead, GridTableRemove, GridTableRename,
    GridTableResize, GridTableTotals, GridTableWay,
};
pub use tabs::{GridSheetColor, GridSheetHide, GridSheetUnhide};
pub use tabsorder::GridSheetMove;
pub use textcolumns::GridTextColumns;
pub use trendlines::GridChartTrendline;
pub use validation::{GridValidationCheck, GridValidationClear, GridValidationSet};
pub use view::{GridSheetFreeze, GridSheetFreezeDelete, GridSheetView, GridSheetZoom};
pub use views::{
    GridViewDelete, GridViewList, GridViewSave, GridViewShow, GridViewSplit, GridViewSplitDelete,
};
pub use whatifs::GridWhatif;
pub use workbookreading::GridWorkbookGet;
pub use xls::GridImportXls;
pub use xlsb::GridImportXlsb;

/// The **caps** of the battery: the bounds it keeps.
///
/// The names are the tree's own, and they are published so that a test
/// beside the battery may name them **in code**: the proof of a bound
/// belongs beside the bound.
pub use dates::MAX_SERIAL;
pub use errors::MAX_ERRORS;
pub use format::MAX_FORMAT_CHARS;
pub use formula::{MAX_FORMULA_COLUMNS, MAX_FORMULA_ROWS};
pub use formulavalues::MAX_VALUE_STEPS;
pub use fractions::{MAX_DENOMINATOR_DIGITS, MAX_FIXED_DENOMINATOR};
pub use headers::MAX_TEXT;
pub use importing::{MAX_IMPORT_COLUMNS, MAX_IMPORT_ROWS};
pub use pdfexport::{MAX_EXPORT_CHARS, MAX_EXPORT_LINES, MAX_HEADER_LINES, MAX_SPARK_POINTS};
pub use pivotfields::MAX_SAMPLES;
pub use printing::MAX_MARGIN;
pub use scaling::{MAX_FIT_PAGES, MAX_SCALE};
pub use solver::{MAX_CONSTRAINTS, MAX_NODES_LP, MAX_PIVOTS, MAX_SOLVER_NODES, MAX_VARS};
pub use spelling::{
    MAX_ISSUES, MAX_RELATED, MAX_SPELLING_LINES, MAX_SPELLING_SUGGESTIONS, MAX_SPELLING_WORD,
};
pub use trendlines::{MAX_ORDER, MAX_PERIOD};
pub use xls::MAX_XLS_CELLS;

/// The grid layer.
///
/// It needs the core, and it says so.
#[derive(Layer)]
#[layer(id = "grid", name = "Grid", requires("core"))]
pub struct GridLayer;

/// A **workbook**.
#[derive(NodeKind)]
#[node_kind(kind = "grid.workbook", label = "Workbook", layer = "grid", evaluates)]
pub struct WorkbookKind;

impl WorkbookKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a workbook **means**: its sheets.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(json!({
            "sheets": node.children.iter().filter(|child| child.kind == "grid.sheet").count(),
        }))
    }
}

/// A **chart**: a picture of a range of a sheet.
///
/// The chart reads a range and the data it shows is **derived**: it is
/// worked out from the cells of the sheet every time it is asked for,
/// so a chart cannot be out of date with the sheet it reads.
#[derive(NodeKind)]
#[node_kind(kind = "grid.chart", label = "Chart", layer = "grid", evaluates)]
pub struct ChartKind;

impl ChartKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a chart **means**: the range it reads, the kind it is and
    /// the data it shows.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(json!({
            "range": node.data.get("range").cloned().unwrap_or(Json::Null),
            "kind": charts::kind_of_chart(node),
            "title": charts::title_of(node),
        }))
    }
}

/// A **form control**: a button, a slider or a spin button.
///
/// The control holds what it is — its kind, its caption, its number and
/// the command it runs — and the sheet it is on holds it.
#[derive(NodeKind)]
#[node_kind(kind = "grid.control", label = "Control", layer = "grid", evaluates)]
pub struct ControlKind;

impl ControlKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a control **means**: its kind, its number and its action.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(json!({
            "kind": node.data.get("kind").cloned().unwrap_or(Json::Null),
            "value": node.data.get("value").cloned().unwrap_or(Json::Null),
            "action": node.data.get("action").cloned().unwrap_or(Json::Null),
        }))
    }
}

/// A **macro**: the recorded behaviour of a workbook.
///
/// The macro holds its **steps** — the commands it runs and the
/// parameters they run with — and its name.
#[derive(NodeKind)]
#[node_kind(kind = "grid.macro", label = "Macro", layer = "grid", evaluates)]
pub struct MacroKind;

impl MacroKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a macro **means**: its name and how many steps it holds.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let steps = node.data.get("steps").and_then(Json::as_array).map(|steps| steps.len()).unwrap_or(0);
        Some(json!({
            "name": node.name,
            "steps": steps,
        }))
    }
}

/// An **equation**: a thing on a sheet that holds a source and the
/// layout of it.
///
/// The layout is a **cache** of what the maths engine said, and the
/// engine may lay the same source out again.
#[derive(NodeKind)]
#[node_kind(kind = "grid.equation", label = "Equation", layer = "grid", evaluates)]
pub struct EquationKind;

impl EquationKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What an equation **means**: its source and the size of it.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let layout = crate::equation::layout_of(node);
        Some(json!({
            "source": node.data.get("source").cloned().unwrap_or(Json::Null),
            "width": layout.get("width").cloned().unwrap_or(Json::Null),
            "height": layout.get("height").cloned().unwrap_or(Json::Null),
        }))
    }
}

/// A **connection**: a named link to another file on disk, and the
/// value it last read.
///
/// The value is a **snapshot**: the file may change, and the document
/// cannot know what the file holds now.
#[derive(NodeKind)]
#[node_kind(kind = "grid.connection", label = "Connection", layer = "grid", evaluates)]
pub struct ConnectionKind;

impl ConnectionKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a connection **means**: the file it links to and the value
    /// it last read.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(json!({
            "path": crate::query::path_of(node),
            "value": crate::query::value_of(node),
        }))
    }
}

/// A **sheet**: a grid of cells, held in the payload.
#[derive(NodeKind)]
#[node_kind(kind = "grid.sheet", label = "Sheet", layer = "grid", evaluates)]
pub struct SheetKind;

impl SheetKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a sheet **means**: how many cells it has, and how many of
    /// them hold a formula.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let cells = cells_of(node);
        let formulas = cells.iter().filter(|(_, cell)| cell.formula.is_some()).count();
        Some(json!({
            "cells": cells.len(),
            "formulas": formulas,
        }))
    }
}

/// The **workbook**: the sheets of the document, by name.
///
/// A formula may read another sheet, and the value of a cell is then a
/// fact about the workbook and not about the sheet: the sheets are
/// gathered here, once, and the evaluation reads them.
pub(crate) fn book_of(document: &Document) -> Book {
    // The **date system** is a fact of the workbook, and every sheet
    // of it is read in that calendar.
    let system = document
        .walk()
        .find(|node| node.kind == "grid.workbook")
        .and_then(|node| node.data.get("date_system").and_then(|system| system.as_str()))
        .and_then(dates::System::parse)
        .unwrap_or_default();
    let mut book = Book::in_system(system);
    for node in document.walk().filter(|node| node.kind == "grid.sheet") {
        book.add(&node.name, cells_of(node));
        // The **hidden rows** of the sheet: a subtotal that is the
        // hundred-and-more form leaves them out.
        let hidden: Vec<u64> = node
            .data
            .get("hidden_rows")
            .and_then(|rows| rows.as_array())
            .map(|rows| rows.iter().filter_map(|row| row.as_u64()).collect())
            .unwrap_or_default();
        book.hide_rows(&node.name, hidden);
        // The **tables** of the sheet: the columns a formula may name.
        if let Some(list) = node.data.get("tables").and_then(|tables| tables.as_array()) {
            for table in list {
                let Some(name) = table.get("name").and_then(|name| name.as_str()) else { continue };
                let Some(range) = table.get("range").and_then(|range| range.as_str()) else { continue };
                let Some((_, area)) = crate::merges::parse_area(range) else { continue };
                let totals = table.get("totals").and_then(|totals| totals.as_bool()).unwrap_or(false);
                book.add_table(&node.name, formula::TableRef { name: name.to_string(), range: area, totals });
            }
        }
        // The **filter** of the sheet: the rows it hides are derived
        // from it.
        if let Some(filter) = node.data.get("filter") {
            // The filter is either **one column** and one criterion, or
            // **groups** of criteria.
            if let Some(groups) = filter.get("groups").and_then(|groups| groups.as_array()) {
                let groups: Vec<Vec<(u32, formula::Criterion)>> = groups
                    .iter()
                    .filter_map(|group| {
                        let group = group.as_array()?;
                        let criteria: Vec<(u32, formula::Criterion)> = group
                            .iter()
                            .filter_map(|criterion| {
                                let column = criterion
                                    .get("column")
                                    .and_then(|column| column.as_str())
                                    .and_then(CellRef::column_index)?;
                                let op =
                                    criterion.get("op").and_then(|op| op.as_str()).unwrap_or("=").to_string();
                                let value = criterion
                                    .get("value")
                                    .and_then(|value| value.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                Some((column, formula::Criterion { op, value }))
                            })
                            .collect();
                        (!criteria.is_empty()).then_some(criteria)
                    })
                    .collect();
                if !groups.is_empty() {
                    book.set_filter(&node.name, formula::Filter::Groups(groups));
                }
            } else if let Some(top10) = filter.get("top10").and_then(|top10| top10.as_object()) {
                // The tree's own **top ten** filter: a column, and the
                // numbers of it that are kept.
                let column =
                    filter.get("column").and_then(|column| column.as_str()).and_then(CellRef::column_index);
                let count = top10.get("count").and_then(|count| count.as_u64()).unwrap_or(10) as u32;
                let percent = top10.get("percent").and_then(|percent| percent.as_bool()).unwrap_or(false);
                let bottom = top10.get("bottom").and_then(|bottom| bottom.as_bool()).unwrap_or(false);
                if let Some(column) = column {
                    book.set_filter(&node.name, formula::Filter::Top10 { column, bottom, percent, count });
                }
            } else if let Some(average) = filter.get("average").and_then(|average| average.as_object()) {
                // The tree's own **above-the-average** filter: a
                // column, and the numbers of it that are kept.
                let column =
                    filter.get("column").and_then(|column| column.as_str()).and_then(CellRef::column_index);
                let above = average.get("above").and_then(|above| above.as_bool()).unwrap_or(true);
                if let Some(column) = column {
                    book.set_filter(&node.name, formula::Filter::Average { column, above });
                }
            } else if let Some(colour) = filter.get("colour").and_then(|colour| colour.as_str()) {
                // The tree's own **colour** filter: a column, and the
                // colour the cells of it carry.
                let column =
                    filter.get("column").and_then(|column| column.as_str()).and_then(CellRef::column_index);
                let font = filter.get("font").and_then(|font| font.as_bool()).unwrap_or(false);
                if let Some(column) = column {
                    book.set_filter(
                        &node.name,
                        formula::Filter::Colour { column, font, colour: colour.to_string() },
                    );
                }
            } else if let Some(values) = filter.get("values").and_then(|values| values.as_array()) {
                // The tree's own **list** filter: a column and the
                // values that are kept.
                let column =
                    filter.get("column").and_then(|column| column.as_str()).and_then(CellRef::column_index);
                let blanks = filter.get("blanks").and_then(|blanks| blanks.as_bool()).unwrap_or(false);
                let values: Vec<String> =
                    values.iter().filter_map(|value| value.as_str().map(|value| value.to_string())).collect();
                if let Some(column) = column {
                    book.set_filter(&node.name, formula::Filter::Values { column, values, blanks });
                }
            } else {
                let column =
                    filter.get("column").and_then(|column| column.as_str()).and_then(CellRef::column_index);
                let op = filter.get("op").and_then(|op| op.as_str()).unwrap_or("=").to_string();
                let value = filter.get("value").and_then(|value| value.as_str()).unwrap_or("").to_string();
                if let Some(column) = column {
                    book.set_filter(
                        &node.name,
                        formula::Filter::Column { column, criterion: formula::Criterion { op, value } },
                    );
                }
            }
        }
        // The **advanced filter** of the sheet: the tree's own, and it is
        // the filter of the sheet when it is there — a sheet has one
        // filter, and the advanced filter is the more general of the two.
        if let Some(advanced) = node.data.get("advanced_filter") {
            let range = advanced.get("range").and_then(|range| range.as_str()).unwrap_or("");
            let criteria = advanced.get("criteria").and_then(|criteria| criteria.as_str()).unwrap_or("");
            let unique = advanced.get("unique").and_then(|unique| unique.as_bool()).unwrap_or(false);
            if let (Some(list), Some(criteria)) =
                (advancedfilter::area_of(range), advancedfilter::area_of(criteria))
            {
                book.set_filter(&node.name, formula::Filter::Advanced { list, criteria, unique });
            }
        }
    }
    // The **names** of the workbook: what a name stands for.
    if let Some(workbook) = document.walk().find(|node| node.kind == "grid.workbook")
        && let Some(names) = workbook.data.get("names").and_then(|names| names.as_object())
    {
        for (name, refers_to) in names {
            let Some(text) = refers_to.as_str() else { continue };
            let Ok((sheet, area)) = names::parse_refers_to(text) else { continue };
            book.add_name(name, formula::Name { sheet, area });
        }
    }
    book
}

/// The cells of a sheet, from its payload.
pub(crate) fn cells_of(node: &Node) -> Cells {
    let mut cells = Cells::new();
    let Some(map) = node.data.get("cells").and_then(|cells| cells.as_object()) else {
        return cells;
    };
    for (address, entry) in map {
        let Some(cell) = CellRef::parse(address) else { continue };
        cells.set_entry(cell, cell_from(entry));
    }
    cells
}

/// A **cell**, from the entry the answer holds.
pub(crate) fn cell_from(entry: &Json) -> Cell {
    let formula = entry.get("formula").and_then(|formula| formula.as_str()).map(|text| text.to_string());
    let value = entry.get("value").map(Value::from_json);
    let format = entry.get("format").and_then(|format| format.as_str()).map(|text| text.to_string());
    let style = entry.get("style").and_then(|style| style.as_str()).map(|text| text.to_string());
    let align = entry.get("align").and_then(formula::Align::from_json);
    let font = entry.get("font").and_then(formula::Font::from_json);
    let locked = entry.get("locked").and_then(|locked| locked.as_bool());
    let fill = entry.get("fill").and_then(|fill| fill.as_str()).map(|fill| fill.to_string());
    let phonetic = entry.get("phonetic").and_then(crate::phonetic::Phonetic::from_json);
    let python = entry.get("python").and_then(crate::python::Python::from_json);
    let mut cell = Cell::default();
    match (value, formula) {
        (_, Some(formula)) => cell.formula = Some(formula),
        (Some(value), None) => cell.value = Some(value),
        (None, None) => {}
    }
    cell.format = format;
    cell.style = style;
    cell.align = align;
    cell.font = font;
    cell.locked = locked;
    cell.fill = fill;
    cell.phonetic = phonetic;
    cell.python = python;
    cell
}

/// The cells of a sheet, into its payload.
pub(crate) fn cells_into(cells: &Cells) -> Json {
    let mut map = serde_json::Map::new();
    for (cell, entry) in cells.iter() {
        map.insert(cell.to_text(), cell_into(entry));
    }
    Json::Object(map)
}

/// The **entry** of a cell, as the answer holds it.
///
/// A cell is more than its value: it holds a formula, a format, a
/// style, an alignment, a font, a fill and a reading, and the entry is
/// all of them.
pub(crate) fn cell_into(entry: &Cell) -> Json {
    let mut one = serde_json::Map::new();
    if let Some(formula) = &entry.formula {
        one.insert("formula".to_string(), Json::String(formula.clone()));
    }
    if let Some(value) = &entry.value {
        one.insert("value".to_string(), value.to_json());
    }
    if let Some(format) = &entry.format {
        one.insert("format".to_string(), Json::String(format.clone()));
    }
    if let Some(style) = &entry.style {
        one.insert("style".to_string(), Json::String(style.clone()));
    }
    if let Some(align) = entry.align {
        one.insert("align".to_string(), align.to_json());
    }
    if let Some(font) = &entry.font {
        one.insert("font".to_string(), font.to_json());
    }
    if let Some(locked) = entry.locked {
        one.insert("locked".to_string(), Json::Bool(locked));
    }
    if let Some(fill) = &entry.fill {
        one.insert("fill".to_string(), Json::String(fill.clone()));
    }
    if let Some(phonetic) = &entry.phonetic {
        one.insert("phonetic".to_string(), phonetic.to_json());
    }
    if let Some(python) = &entry.python {
        one.insert("python".to_string(), python.to_json());
    }
    Json::Object(one)
}

/// The cell at an address, or the error that says there is no such cell.
pub(crate) fn cell_at(text: &str, id: &str) -> Result<CellRef, EngineError> {
    CellRef::parse(text.trim())
        .ok_or_else(|| EngineError::Failed { id: id.to_string(), message: format!("`{text}` is not a cell") })
}

/// The cells of a sheet, from a node, to change them.
pub(crate) fn sheet_cells_mut(node: &mut Node) -> Cells {
    cells_of(node)
}

/// The **custom lists** of the workbook a sheet is in.
///
/// A custom list is a list of words a fill may step through, and the
/// lists belong to the **workbook** — as they do in the tree.
pub fn custom_lists_of(session: &Session, sheet: u64) -> Vec<Vec<String>> {
    let Some(book) =
        session.document().walk().find(|node| node.children.iter().any(|child| child.id == sheet))
    else {
        return Vec::new();
    };
    book.data
        .get("custom_lists")
        .and_then(|lists| lists.as_array())
        .map(|lists| {
            lists
                .iter()
                .filter_map(|list| {
                    let words: Vec<String> = list
                        .as_array()?
                        .iter()
                        .filter_map(|word| word.as_str().map(|word| word.to_string()))
                        .collect();
                    Some(words)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The **date system** of the workbook a sheet is in.
///
/// The system is a fact of the **workbook**, as it is in the tree: the
/// workbook says which calendar its serials are counted in, and every
/// date in every sheet of it is read in that calendar.
pub fn system_of(session: &Session, sheet: u64) -> dates::System {
    let Some(book) =
        session.document().walk().find(|node| node.children.iter().any(|child| child.id == sheet))
    else {
        return dates::System::default();
    };
    book.data
        .get("date_system")
        .and_then(|system| system.as_str())
        .and_then(dates::System::parse)
        .unwrap_or_default()
}

/// The **styles** of the workbook a sheet is in: their names and the
/// formats they carry.
///
/// A style is a **named format** of the workbook, and it is shared: a
/// hundred cells that name one style carry one format.
pub fn styles_of(session: &Session, sheet: u64) -> Vec<crate::styles::Style> {
    let Some(book) =
        session.document().walk().find(|node| node.children.iter().any(|child| child.id == sheet))
    else {
        return Vec::new();
    };
    crate::styles::styles_of_book(book)
}

/// The **locks** the styles of a workbook carry.
///
/// The styles are the workbook's, and the lock of a style is the lock
/// of the cells that name it: the lock is read where the cells are
/// checked, and the styles are read there too.
pub fn style_locks(session: &Session, sheet: u64) -> Vec<(String, Option<bool>)> {
    styles_of(session, sheet).into_iter().map(|style| (style.name, style.locked)).collect()
}

/// The **format** a cell is written with.
///
/// A cell may name a **style** of the workbook, and the style carries a
/// format: the cell is then written with the style's format.
///
/// The tree's rule: a style whose format is *General* does not change
/// the cell's format — the cell keeps its own. And a cell that names a
/// style that is not there keeps its own format as well.
pub fn format_of(session: &Session, sheet: u64, cells: &Cells, cell: CellRef) -> Format {
    match format_code_of(session, sheet, cells, cell) {
        Some(code) => Format::parse(&code).unwrap_or(Format::General),
        None => Format::General,
    }
}

/// The **format code** a cell is written with.
///
/// The same rule as the format itself: the code of the style the cell
/// names, if it names one that has a format, and the cell's own code
/// otherwise.
pub fn format_code_of(session: &Session, sheet: u64, cells: &Cells, cell: CellRef) -> Option<String> {
    if let Some(name) = cells.style(cell) {
        let styles = styles_of(session, sheet);
        if let Some(style) = styles.iter().find(|style| style.name == name) {
            let format = Format::parse(&style.format).unwrap_or(Format::General);
            if format != Format::General {
                return Some(style.format.clone());
            }
        }
    }
    cells.format(cell).map(|code| code.to_string())
}

commands! {
    /// Put a **workbook** in the document.
    grid.workbook.add {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        example,
        params: {
            /// What to call it.
            name: Text,
        },
        run: {
            let name = self.name.0.clone();
            if name.trim().is_empty() {
                return Err(EngineError::Failed {
                    id: "grid.workbook.add".to_string(),
                    message: "a workbook has a name".to_string(),
                });
            }
            // A workbook carries the **date system** its serials are
            // counted in, as the tree's workbook does.
            let id = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                "grid.workbook",
                None,
                json!({
                    "date_system": dates::System::default().name(),
                    "custom_lists": Vec::<String>::new(),
                    "styles": Vec::<String>::new(),
                }),
            );
            Ok(Outcome::changed(format!("added the workbook `{name}`"))
                .with_data(json!({ "id": id, "name": name })))

        }
    }

    /// **Add** a **custom list** to a workbook.
    ///
    /// A custom list is a list of words a fill may step through: the
    /// tree's own lists are the days of the week, the months and the
    /// quarters, and a custom list is one of your own.
    ///
    /// The words are given **one per line**, because a word is a line and
    /// a line may not be two words. A list of **one** word is not a list,
    /// and two words that are the same are one word twice — so both are
    /// refused.
    grid.workbook.list.add {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The workbook the list belongs to.
            workbook: NodeRef,
            /// The words of the list, one per line.
            words: Text,
        },
        run: {
            let id = "grid.workbook.list.add".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is a `{}` and not a workbook", node.kind),
                });
            }
            let words: Vec<String> = self
                .words
                .0
                .lines()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .collect();
            if words.len() < 2 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a list of one word is not a list".to_string(),
                });
            }
            // The tree's list is found by **membership**, so two words
            // that are the same are one word twice: the fill would find
            // the first and never the second.
            for (index, word) in words.iter().enumerate() {
                if words[..index].iter().any(|other| other.eq_ignore_ascii_case(word)) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{word}` is in the list twice, and a fill would find the first of them"
                        ),
                    });
                }
            }
            let mut lists =
                node.data.get("custom_lists").and_then(|lists| lists.as_array()).cloned().unwrap_or_default();
            lists.push(json!(words));
            if let Some(node) = session.document_mut()?.node_mut(workbook) {
                node.data["custom_lists"] = json!(lists);
            }
            Ok(Outcome::changed(format!("the workbook `{workbook}` has a list of {} words", words.len()))
                .with_data(json!({ "workbook": workbook, "words": words })))

        }
    }

    /// **Take away** a **custom list** of a workbook.
    ///
    /// The list is named by its **place**: the first list, the second
    /// list, and so on.
    grid.workbook.list.remove {
        area: "grid",
        layer: "grid",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The workbook the list belongs to.
            workbook: NodeRef,
            /// Which list: the first is 1, the second is 2, and so on.
            list: Number,
        },
        run: {
            let id = "grid.workbook.list.remove".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is a `{}` and not a workbook", node.kind),
                });
            }
            let which = self.list.0;
            if !which.is_finite() || which.fract() != 0.0 || which < 1.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a list is named by its place, and the first list is the first".to_string(),
                });
            }
            let which = which as usize - 1;
            let mut lists =
                node.data.get("custom_lists").and_then(|lists| lists.as_array()).cloned().unwrap_or_default();
            if which >= lists.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the workbook `{workbook}` has {} lists", lists.len()),
                });
            }
            let removed = lists.remove(which);
            if let Some(node) = session.document_mut()?.node_mut(workbook) {
                node.data["custom_lists"] = json!(lists);
            }
            Ok(Outcome::changed(format!("the workbook `{workbook}` has one list less"))
                .with_data(json!({ "workbook": workbook, "list": which + 1, "removed": removed })))

        }
    }

    /// **Set** the **date system** of a workbook.
    ///
    /// The system is the calendar the workbook's serials are counted in:
    /// the `1900` system counts from the 31st of December 1899 and has the
    /// 29th of February of 1900 in it — the day that never happened — and
    /// the `1904` system counts from the 1st of January 1904 and has no
    /// such day.
    ///
    /// The two are 1462 days apart, so every date in the workbook moves.
    grid.workbook.date.system {
        area: "grid",
        layer: "grid",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The workbook.
            workbook: NodeRef,
            /// `1900` or `1904`.
            system: Text,
        },
        run: {
            let id = "grid.workbook.date.system".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is a `{}` and not a workbook", node.kind),
                });
            }
            let system = dates::System::parse(&self.system.0).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!(
                    "`{}` is not a date system: a date system is `1900` or `1904`",
                    self.system.0.trim()
                ),
            })?;
            if let Some(node) = session.document_mut()?.node_mut(workbook) {
                node.data["date_system"] = json!(system.name());
            }
            Ok(Outcome::changed(format!(
                "the workbook `{workbook}` counts its days in the {} system",
                system.name()
            ))
            .with_data(json!({ "workbook": workbook, "system": system.name() })))

        }
    }

    /// Put a **sheet** in a workbook.
    grid.sheet.add {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The workbook it goes in.
            workbook: NodeRef,
            /// What to call it.
            name: Text,
        },
        run: {
            let name = self.name.0.trim().to_string();
            let workbook = self.workbook.0;
            // The **structure** of a protected workbook is not changed.
            crate::protection::refuse_structure(session, workbook, "grid.sheet.add")?;
            // The **rules** of a sheet's name are the rules of the name and
            // not of the command that writes it: the tree's `check_sheet_name`
            // is used when a sheet is added and when it is renamed, and here
            // they are one rule with two doors.
            //
            // The uniqueness is the tree's: a name is taken **in the
            // workbook**, and two workbooks may hold sheets of one name.
            let taken: Vec<String> = session
                .document()
                .node(workbook)
                .map(|node| {
                    node.children
                        .iter()
                        .filter(|child| child.kind == "grid.sheet")
                        .map(|child| child.name.clone())
                        .collect()
                })
                .unwrap_or_default();
            let taken = taken.iter().find(|other| other.eq_ignore_ascii_case(&name)).cloned();
            if let Some(reason) = sheetnames::why_not(&name, taken.as_deref()) {
                return Err(EngineError::Failed { id: "grid.sheet.add".to_string(), message: reason });
            }
            if session.document().node(workbook).is_none() {
                return Err(EngineError::Failed {
                    id: "grid.sheet.add".to_string(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            }
            let id = session.document_mut()?.add_node_with_under(
                Some(workbook),
                name.clone(),
                "grid.sheet",
                None,
                json!({
                    "cells": {},
                    "view": crate::view::SheetView::default().to_json(),
                    "zoom": 100,
                }),
            );
            Ok(Outcome::changed(format!("added the sheet `{name}`")).with_data(json!({ "id": id, "name": name })))

        }
    }

    /// Put a **value** in a cell.
    grid.cell.set {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The sheet it goes in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The value: a number, a text or a boolean.
            value: Json,
        },
        run: {
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, "grid.cell.set")?;
            let value = Value::from_json(&self.value);
            // The **locks** the styles of the workbook carry: they are
            // read before the document is borrowed for the change.
            let locks = crate::style_locks(session, sheet);
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: "grid.cell.set".to_string(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: "grid.cell.set".to_string(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            merges::refuse_covered(node, &[cell], "grid.cell.set")?;
            crate::protection::refuse_locked(node, &locks, &[cell], "grid.cell.set")?;
            let mut cells = sheet_cells_mut(node);
            // The **header** of a table: the text that names a column.
            let before = cells.clone();
            cells.set_value(cell, value.clone());
            node.data["cells"] = cells_into(&cells);
            // A **change of a header** follows the formulas that name it.
            let followed = crate::tables::follow_headers(session, sheet, &before, &cells);
            Ok(Outcome::changed(format!("set the cell {}", cell.to_text()))
                .with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "value": value.to_json(),
                    "followed": followed,
                })))

        }
    }

    /// Put a **number format** on a cell.
    ///
    /// The formats this tree knows are `general`, `0`, `0.00`, `#,##0`,
    /// `#,##0.00`, `0%` and `0.00%`. A format that is **not one of them**
    /// is refused: a format that is quietly ignored is a format the user
    /// believes in and the program does not have.
    ///
    /// A cell may be formatted **before it has a value**, and the format
    /// is the cell's own: the tree's format is a style and a style is
    /// shared, and here a hundred cells with one format carry a hundred
    /// formats.
    grid.cell.format {
        area: "grid",
        layer: "grid",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The sheet it is in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The format: `general`, `0`, `0.00`, `#,##0`, `#,##0.00`, `0%` or
            /// `0.00%` — or the **name** of a format, such as `currency` or
            /// `scientific`.
            format: Text,
        },
        run: {
            let id = "grid.cell.format".to_string();
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, &id)?;
            let given = self.format.0.trim().to_string();
            if given.chars().count() > MAX_FORMAT_CHARS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a format is at most {MAX_FORMAT_CHARS} characters long"),
                });
            }
            // A format is given by its **code** or by its **name**, and the
            // code is kept: the name is a way of saying the code.
            let code = match formatnames::resolve(&given) {
                Ok(code) => code,
                Err(refusal) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: formatnames::message(&given, &refusal),
                    });
                }
            };
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            crate::protection::refuse_format(node, &id)?;
            let mut cells = sheet_cells_mut(node);
            cells.set_format(cell, Some(code.clone()));
            node.data["cells"] = cells_into(&cells);
            Ok(Outcome::changed(format!("the cell {} is formatted `{code}`", cell.to_text()))
                .with_data(json!({ "sheet": sheet, "cell": cell.to_text(), "format": code })))

        }
    }

    /// Put a **date** in a cell.
    ///
    /// A date in a spreadsheet is a **number** and a **format**: the number
    /// is the number of days since the 30th of December 1899, and the
    /// format says that the number is a date and how it is written. This
    /// command puts both of them in the cell.
    ///
    /// The date is written as `2026-10-26`, and a date that did not
    /// happen — the 30th of February — is refused.
    grid.cell.date {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The sheet it goes in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The date, as `2026-10-26`.
            date: Text,
            /// The format the date is written with. The default is
            /// `yyyy-mm-dd`, and a format that is not a date format is
            /// refused.
            format: Option<Text>,
        },
        run: {
            let id = "grid.cell.date".to_string();
            let sheet = self.sheet.0;
            // The **locks** the styles of the workbook carry: they are
            // read before the document is borrowed for the change.
            let locks = crate::style_locks(session, sheet);
            let cell = cell_at(&self.cell.0, &id)?;
            // The **date system** of the workbook the sheet is in: the
            // date is written in that calendar and the serial is that
            // calendar's.
            let system = system_of(session, sheet);
            let (date, shape) = dates::parse(&self.date.0, system).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!(
                    "`{}` is not a date: a date is written as 2026-10-26, 10/26/2026 or 4-Mar-2026, and it is a day that happened",
                    self.date.0.trim()
                ),
            })?;
            let serial = dates::to_serial(date.year, date.month, date.day, system).ok_or_else(|| {
                EngineError::Failed { id: id.clone(), message: format!("`{}` is not a date", self.date.0.trim()) }
            })?;
            let style = match &self.format {
                Some(code) => {
                    // A date format is given by its **code** or by its
                    // **name**, and the name says a date shape.
                    let given = code.0.trim().to_string();
                    let said = match crate::formatnames::resolve(&given) {
                        Ok(code) => code,
                        Err(refusal) => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: crate::formatnames::message(&given, &refusal),
                            });
                        }
                    };
                    DateStyle::parse(&said).ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{said}` is not a date format: the date formats are `yyyy-mm-dd`, `dd/mm/yyyy`, `m/d/yyyy`, `d-mmm-yyyy`, `mmm`, `mmmm`, `ddd`, `dddd`, `yyyy` and `dddd, mmmm dd, yyyy`"
                        ),
                    })?
                }
                // The **shape** the date was written in is the format it is
                // written with, as the tree has it: a date written as
                // `10/26/2026` is written as `10/26/2026`.
                None => DateStyle::parse(shape).unwrap_or(DateStyle::Iso),
            };
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            merges::refuse_covered(node, &[cell], &id)?;
            crate::protection::refuse_locked(node, &locks, &[cell], &id)?;
            let mut cells = sheet_cells_mut(node);
            cells.set_value(cell, Value::Number(serial));
            cells.set_format(cell, Some(style.code().to_string()));
            node.data["cells"] = cells_into(&cells);
            Ok(Outcome::changed(format!("set the cell {} to the date {}", cell.to_text(), date.to_text()))
                .with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "date": date.to_text(),
                    "serial": serial,
                    "format": style.code(),
                })))

        }
    }

    /// Put a **time** in a cell.
    ///
    /// A time in a spreadsheet is a **number** and a **format**: the number
    /// is the fraction of the day the time is, and the format says that the
    /// number is a time and how it is written.
    ///
    /// The time is written as `13:45`, `13:45:30` or `1:45 pm`, and a time
    /// that did not happen — the 13th of the 60th minute — is refused.
    grid.cell.time {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The sheet it goes in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The time, as `13:45` or `1:45 pm`.
            time: Text,
            /// The format the time is written with. The default is the format
            /// the time was written in, and a format that is not a time format
            /// is refused.
            format: Option<Text>,
        },
        run: {
            let id = "grid.cell.time".to_string();
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, &id)?;
            // The **locks** the styles of the workbook carry: they are
            // read before the document is borrowed for the change.
            let locks = crate::style_locks(session, sheet);
            let (time, shape) = dates::parse_time(&self.time.0).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!(
                    "`{}` is not a time: a time is written as 13:45, 13:45:30 or 1:45 pm, and it is a time that happened",
                    self.time.0.trim()
                ),
            })?;
            let style = match &self.format {
                Some(code) => {
                    // A time format is given by its **code** or by its
                    // **name**, and the name says a clock shape.
                    let given = code.0.trim().to_string();
                    let said = match crate::formatnames::resolve(&given) {
                        Ok(code) => code,
                        Err(refusal) => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: crate::formatnames::message(&given, &refusal),
                            });
                        }
                    };
                    TimeStyle::parse(&said).ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{said}` is not a time format: the time formats are `h`, `hh`, `h:mm`, `hh:mm`, `h:mm:ss`, `hh:mm:ss`, `h AM/PM`, `h:mm AM/PM`, `h:mm:ss AM/PM`, `hh:mm:ss AM/PM`, `[h]:mm`, `[h]:mm:ss` and `[mm]:ss`"
                        ),
                    })?
                }
                // The **shape** the time was written in is the format it is
                // written with, as the tree has it: a time written as
                // `1:45 pm` is written as `1:45 pm`.
                None => TimeStyle::parse(shape).unwrap_or(TimeStyle::HourMinute),
            };
            let serial = dates::time_fraction(time.hour, time.minute, time.second);
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            merges::refuse_covered(node, &[cell], &id)?;
            crate::protection::refuse_locked(node, &locks, &[cell], &id)?;
            let mut cells = sheet_cells_mut(node);
            cells.set_value(cell, Value::Number(serial));
            cells.set_format(cell, Some(style.code().to_string()));
            node.data["cells"] = cells_into(&cells);
            Ok(Outcome::changed(format!("set the cell {} to the time {}", cell.to_text(), time.to_text()))
                .with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "time": time.to_text(),
                    "serial": serial,
                    "format": style.code(),
                })))

        }
    }

    /// The **text** a cell shows.
    ///
    /// The text is the **value** of the cell written with its format, and
    /// the value of a formula cell is computed: a cell that holds a
    /// formula has no value until it is calculated, and this is the
    /// calculation.
    grid.cell.text {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The sheet it is in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
        },
        run: {
            let id = "grid.cell.text".to_string();
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, &id)?;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            let name = node.name.clone();
            let cells = cells_of(node);
            // The **value**: the one the cell holds, or the one its formula
            // computes.
            let value = match cells.get(cell) {
                Some(entry) => match (&entry.value, &entry.formula) {
                    (Some(value), _) => value.clone(),
                    (None, Some(_)) => {
                        let book = book_of(session.document());
                        book.value_of(&name, cell)
                    }
                    (None, None) => Value::Empty,
                },
                None => Value::Empty,
            };
            // The **format** the cell is written with: the **conditional**
            // format that matches it, if there is one — a rule is on top
            // of a fact — and otherwise the format of the style it names,
            // if it names one, and its own otherwise.
            let book = crate::book_of(session.document());
            let facts = conditional::Facts::of(&book, node);
            let format = match conditional::format_for(
                &book,
                node,
                cell,
                &value,
                crate::system_of(session, sheet),
                &facts,
            ) {
                Some(code) => Format::parse(&code).unwrap_or(Format::General),
                None => format_of(session, sheet, &cells, cell),
            };
            // The **fill** of the text: the formats that fill the cell are
            // written in the width of the column they are in.
            let width = sizes::column_width(node, cell.col);
            let text = format.text_in(&value, system_of(session, sheet), width);
            Ok(Outcome::new(format!("{} shows `{text}`", cell.to_text())).with_data(
                json!({ "sheet": sheet, "cell": cell.to_text(), "text": text, "value": value.to_json() }),
            ))

        }
    }

    /// Put a **formula** in a cell.
    ///
    /// A formula that does not parse is refused, and so is one that reads
    /// itself: the cycle is found **here**, and not later in the middle of
    /// a recalculation.
    grid.formula.set {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The sheet it goes in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The formula, with or without its `=`.
            formula: Text,
        },
        run: {
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, "grid.formula.set")?;
            formula::set_formula(session, sheet, cell, &self.formula.0, "grid.formula.set")
        }
    }

    /// Empty a **cell**.
    grid.cell.clear {
        area: "grid",
        layer: "grid",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The sheet it is in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
        },
        run: {
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, "grid.cell.clear")?;
            // The **locks** the styles of the workbook carry: they are
            // read before the document is borrowed for the change.
            let locks = crate::style_locks(session, sheet);
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: "grid.cell.clear".to_string(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            crate::protection::refuse_locked(node, &locks, &[cell], "grid.cell.clear")?;
            let mut cells = sheet_cells_mut(node);
            let was_there = cells.clear(cell);
            node.data["cells"] = cells_into(&cells);
            // The **note** and the **link** go with the cell: the tree's
            // *clear all* takes the comment and the hyperlink of the cell
            // with it.
            let mut notes = notes::notes_of(node);
            let had_note = notes.remove(&cell.to_text()).is_some();
            node.data["notes"] = notes::notes_into(&notes);
            // The **comment** goes with the cell too: the tree's *clear
            // all* takes the comment of the cell with it.
            let mut comments = comments::comments_of(node);
            let had_comment = comments.remove(&cell.to_text()).is_some();
            node.data["comments"] = comments::comments_into(&comments);
            let mut links = links::links_of(node);
            let had_link = links.remove(&cell.to_text()).is_some();
            node.data["links"] = links::links_into(&links);
            // The **border** goes with the cell: the tree's *clear all*
            // takes the style of the cell with it, and the border is part
            // of the style.
            let had_border = crate::borders::take_borders(node, &cell.to_text());
            Ok(Outcome::changed(format!("emptied the cell {}", cell.to_text())).with_data(json!({
                "sheet": sheet,
                "cell": cell.to_text(),
                "was_there": was_there,
                "had_note": had_note,
                "had_comment": had_comment,
                "had_link": had_link,
                "had_border": had_border,
            })))

        }
    }

    /// The **precedents** of a cell: the areas its formula reads.
    ///
    /// The tree's own flag: `all` says the trace is at **every** level and
    /// not only the first one, and then the answer is the **cells** the
    /// chain reads and not the areas — the tree's own rule, because at the
    /// first level the areas are what a formula reads and at every level
    /// the cells are what is read.
    grid.precedents {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The sheet it is in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// Whether the trace is at **every** level and not only the first.
            all: Option<Bool>,
        },
        run: {
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, "grid.precedents")?;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: "grid.precedents".to_string(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            let cells = cells_of(node);
            let Some(entry) = cells.get(cell) else {
                return Err(EngineError::Failed {
                    id: "grid.precedents".to_string(),
                    message: format!("the cell {} is empty", cell.to_text()),
                });
            };
            let Some(formula) = &entry.formula else {
                return Err(EngineError::Failed {
                    id: "grid.precedents".to_string(),
                    message: format!("the cell {} holds no formula", cell.to_text()),
                });
            };
            let expression = formula::parse(formula).map_err(|error| EngineError::Failed {
                id: "grid.precedents".to_string(),
                message: error.message,
            })?;
            let book = book_of(session.document());
            let name = node.name.clone();
            // The trace at **every** level: the cells the chain reads.
            if self.all.unwrap_or(Bool(false)).0 {
                let cells = trace::precedent_cells(&book, &name, cell);
                let count = cells.len();
                return Ok(Outcome::new(format!("{count} cell(s)")).with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "all": true,
                    "precedents": cells
                        .iter()
                        .map(|(sheet, cell)| json!({ "sheet": sheet, "cell": cell.to_text() }))
                        .collect::<Vec<_>>(),
                })));
            }
            let expression = book.resolved(&expression, &node.name, Some(cell));
            let areas = formula::precedents(&expression, book.names());
            Ok(Outcome::new(format!("{} area(s)", areas.len())).with_data(json!({
                "sheet": sheet,
                "cell": cell.to_text(),
                "precedents": areas
                    .iter()
                    .map(|reference| json!({
                        "area": reference.area.to_text(),
                        "sheet": reference.sheet,
                        "cells": reference.area.count(),
                    }))
                    .collect::<Vec<_>>(),
            })))

        }
    }

    /// The **dependents** of a cell: the cells whose formulas read it.
    grid.dependents {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The sheet it is in.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// Whether the trace is at **every** level and not only the first.
            all: Option<Bool>,
        },
        run: {
            let sheet = self.sheet.0;
            let cell = cell_at(&self.cell.0, "grid.dependents")?;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: "grid.dependents".to_string(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            let name = node.name.clone();
            // The dependents of a cell are the cells that read it, in this
            // sheet **or in another**: a formula in `Sheet2` that reads
            // `Sheet1!A1` depends on it.
            let book = book_of(session.document());
            // The trace at **every** level: the cells that read the cell,
            // and the cells that read those.
            if self.all.unwrap_or(Bool(false)).0 {
                let cells = trace::dependent_cells(&book, &name, cell);
                let count = cells.len();
                return Ok(Outcome::new(format!("{count} dependent(s)")).with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "all": true,
                    "dependents": cells
                        .iter()
                        .map(|(sheet, cell)| json!({ "sheet": sheet, "cell": cell.to_text() }))
                        .collect::<Vec<_>>(),
                })));
            }
            let mut dependents: Vec<Json> = Vec::new();
            for sheet_node in session.document().walk().filter(|node| node.kind == "grid.sheet") {
                let cells = cells_of(sheet_node);
                for (other, entry) in cells.iter() {
                    let Some(formula) = &entry.formula else { continue };
                    let Ok(expression) = formula::parse(formula) else { continue };
                    let expression = book.resolved(&expression, &sheet_node.name, Some(other));
                    for reference in formula::precedents(&expression, book.names()) {
                        // A reference that names no sheet is a reference to
                        // the sheet the formula is in, and a reference that
                        // names another sheet does not read this cell.
                        let read = reference.sheet.as_deref().unwrap_or(sheet_node.name.as_str());
                        if read != name {
                            continue;
                        }
                        if reference.area.covers(cell) {
                            dependents.push(json!({
                                "sheet": sheet_node.name,
                                "cell": other.to_text(),
                                "reads": reference.to_text(),
                            }));
                            break;
                        }
                    }
                }
            }
            let count = dependents.len();
            Ok(Outcome::new(format!("{count} dependent(s)")).with_data(json!({
                "sheet": sheet,
                "cell": cell.to_text(),
                "dependents": dependents,
            })))

        }
    }

    /// The **values** of a sheet: every formula, computed.
    ///
    /// The same thing the evaluator says, as a command: an agent asks for
    /// the numbers.
    grid.calc {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The sheet to calculate.
            sheet: NodeRef,
        },
        run: {
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: "grid.calc".to_string(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            let name = node.name.clone();
            let cells = cells_of(node);
            let book = book_of(session.document());
            let mut values = serde_json::Map::new();
            for (cell, entry) in cells.iter() {
                if entry.formula.is_none() {
                    continue;
                }
                values.insert(cell.to_text(), book.value_of(&name, cell).to_json());
            }
            let count = values.len();
            Ok(Outcome::new(format!("{count} value(s)")).with_data(json!({
                "sheet": sheet,
                "cells": Json::Object(values),
            })))

        }
    }
}

/// The evaluator: the **values** of a sheet.
///
/// Every formula is computed, every time, from the cells it reads. No
/// value is stored, so no value can be wrong.
#[derive(Evaluator)]
#[evaluator(id = "grid.calc", label = "Calc", layer = "grid")]
pub struct CalcEvaluator;

impl CalcEvaluator {
    /// The values of every sheet that has a formula in it.
    fn evaluate(document: &Document) -> Plan {
        let mut plan = Plan::new();
        for node in document.walk() {
            if node.kind != "grid.sheet" {
                continue;
            }
            let cells = cells_of(node);
            let book = book_of(document);
            let mut values = serde_json::Map::new();
            for (cell, entry) in cells.iter() {
                if entry.formula.is_none() {
                    continue;
                }
                let value = book.value_of(&node.name, cell);
                values.insert(cell.to_text(), value.to_json());
            }
            plan.items.push(PlanItem {
                node: node.id,
                kind: "grid.calc".to_string(),
                value: json!({ "cells": Json::Object(values) }),
            });
        }
        plan
    }
}

/// The panel that shows the workbook.
#[derive(Panel)]
#[panel(
    id = "panel.grid",
    label = "Grid",
    layer = "grid",
    commands(
        "grid.workbook.add",
        "grid.sheet.add",
        "grid.cell.set",
        "grid.formula.set",
        "grid.calc",
        "grid.range.fill"
    )
)]
pub struct GridPanel;

// The whole of the battery, on every target.
craftkit_sdk::plugin_anchor!(
    GridLayer,
    WorkbookKind,
    SheetKind,
    ChartKind,
    ScenarioKind,
    GridWorkbookAdd,
    GridSheetAdd,
    GridSheetRename,
    GridSheetMove,
    GridCellClearContents,
    GridCellClearFormat,
    GridCellLinkDelete,
    GridCellNoteDelete,
    GridFind,
    GridCellLinkGet,
    GridCellNoteGet,
    GridCellGet,
    GridRangeRead,
    GridSheetProtect,
    GridCellLinkSet,
    GridCellNoteSet,
    GridSort,
    GridReplace,
    GridExportCsv,
    GridTableLabel,
    GridTextColumns,
    GridDuplicatesRemove,
    GridCellBorderSet,
    GridCellBorderGet,
    GridCellBorderClear,
    GridRowInsert,
    GridRowDelete,
    GridColumnInsert,
    GridColumnDelete,
    GridRowGroup,
    GridRowUngroup,
    GridRowGroups,
    GridColumnGroup,
    GridColumnUngroup,
    GridColumnGroups,
    GridSheetSummary,
    GridPivotGrandtotals,
    GridPivotFilter,
    GridPivotSort,
    GridPivotGroup,
    GridPivotShowas,
    GridPivotSubtotals,
    GridDataSubtotal,
    GridPictureSet,
    GridPictureRead,
    GridPictureRemove,
    GridSparklineSet,
    GridScenarioAdd,
    GridFilterAdvanced,
    GridScenarioList,
    GridScenarioShow,
    GridScenarioDelete,
    GridScenarioSummary,
    GridSparklineRead,
    GridSparklineRemove,
    GridPivotCreate,
    GridPivotRead,
    GridPivotRemove,
    GridTableCreate,
    GridTableRead,
    GridTableFields,
    GridTableRename,
    GridTableTotals,
    GridTableWay,
    GridTableResize,
    GridTableRemove,
    GridSheetUnprotect,
    GridSheetRemove,
    GridCellSet,
    GridFormulaSet,
    GridFormulaValues,
    GridErrors,
    GridNumbersStoredAsText,
    GridNumbersConvert,
    GridNameSet,
    GridNameDelete,
    GridMergeSet,
    GridMergeClear,
    GridRowHeight,
    GridColumnWidth,
    GridRowHide,
    GridRowShow,
    GridColumnHide,
    GridColumnShow,
    GridFilterSet,
    GridFilterGroupsSet,
    GridFilterClear,
    GridWhatif,
    GridGoal,
    GridImportCsv,
    GridImportJson,
    GridPrintPaper,
    GridPrintOrientation,
    GridPrintMargins,
    GridPrintRead,
    GridPrintPages,
    GridPrintArea,
    GridPrintBreak,
    GridPrintTitles,
    GridPrintScale,
    GridPrintFit,
    GridPrintHeader,
    GridPrintFooter,
    GridPrintGridlines,
    GridPrintHeadings,
    GridGoalScan,
    GridFilterRows,
    GridConditionalSet,
    GridConditionalClear,
    GridConditionalCheck,
    GridCellClear,
    GridPrecedents,
    GridDependents,
    GridCalc,
    GridRangeFill,
    GridFlashFill,
    GridCellFormat,
    GridCellTime,
    GridCellText,
    CalcEvaluator,
    GridPanel
);
