//! The **formula** of a cell.
//!
//! A cell may hold a **formula** — `=SUM(ABOVE)`, `=B2*2` — and the
//! **value** of such a cell is **derived**: it is worked out from the
//! formula every time it is asked for, and it is never stored.
//!
//! The rules:
//!
//! - a formula is written in a cell as an **object** with a `formula`
//!   in it, and the formula is the text that follows the `=`;
//! - a formula that cannot be worked out is **refused** — a syntax
//!   error, a function the tree does not have, a cell that is not
//!   there — and it is never stored;
//! - a formula names a cell by its **column** — `A` is the first — and
//!   its **row** — `1` is the first;
//! - the **directions** — `ABOVE`, `LEFT`, `RIGHT`, `BELOW` — are the
//!   first run of numbers in that direction: the cells next to the
//!   formula's cell are skipped while they hold no number, and the
//!   numbers are taken up to the next cell that holds none;
//! - the **functions** are `SUM`, `AVERAGE`, `COUNT`, `MIN`, `MAX` and
//!   `PRODUCT`, and a function needs its arguments: `=SUM()` is a
//!   syntax error;
//! - a **cell** holds a number, and a cell that holds the **text** of a
//!   number holds that number: the text `3` says the number three.
//!
//! And every reading is **bounded**: the formula is not long, the
//! parentheses are not deep, and the cells a formula reads are not
//! many — so a formula that reads itself is refused rather than left
//! to run for ever.
//!
//! # What the port found
//!
//! - **The upstream stores the result of a formula in the cell** and
//!   works it out again when the fields are updated. Here the result
//!   is **derived**: the formula is the only thing stored, and the
//!   value follows it.
//! - **The upstream's formulas have switches** — a numeric picture, a
//!   number format, a capitalisation — and **its numbers follow the
//!   locale**. Here there is one number format and no locale: a number
//!   is a number.
//! - **The upstream reads a cell's text as a number in the locale of
//!   the document**. Here a cell that holds the text of a number holds
//!   that number, whatever the locale is.

use craftkit_sdk::serde_json::Value as Json;

/// How long a formula may be, in characters.
pub const MAX_FORMULA: usize = 512;

/// How deep the parentheses of a formula may be.
pub const MAX_FORMULA_DEPTH: usize = 32;

/// How many cells one formula may read.
pub const MAX_FORMULA_CELLS: usize = 10_000;

/// How many formulas deep one formula may read.
pub const MAX_FORMULA_CHAIN: usize = 32;

/// The **formula** a cell holds, if it holds one.
///
/// A cell holds a formula as an **object** with a `formula` in it, and
/// the text of the formula is the text that follows the `=`.
pub fn formula_of(cell: &Json) -> Option<String> {
    cell.get("formula")
        .and_then(|formula| formula.as_str())
        .map(|formula| formula.trim().to_string())
        .filter(|formula| !formula.is_empty())
}

/// The **value** of a cell: what it holds, or what its formula gives.
///
/// A cell that holds no formula holds what it holds. A cell that holds
/// a formula holds the number the formula gives — and a formula that
/// cannot be worked out has **no value**, and says why.
pub fn value_of(rows: &[Vec<Json>], row: usize, column: usize) -> Result<Json, String> {
    let Some(cells) = rows.get(row) else {
        return Err(format!("the table has no row {}", row + 1));
    };
    let Some(cell) = cells.get(column) else {
        return Err(format!("the table has no column {}", letter_of(column)));
    };
    let Some(formula) = formula_of(cell) else {
        return Ok(cell.clone());
    };
    let value = evaluate(rows, row, column, &formula)?;
    Ok(Json::from(value))
}

/// The **number** a formula gives, worked out as if the formula were in
/// the cell.
///
/// A formula that cannot be worked out says why: a syntax error, a
/// function the tree does not have, a cell that is not there.
pub fn evaluate(rows: &[Vec<Json>], row: usize, column: usize, formula: &str) -> Result<f64, String> {
    let here =
        Here { rows, row, column, own: formula.to_string(), visits: std::cell::Cell::new(0), depth: 0 };
    here.number_of(formula)
}

/// The **operator** of a formula.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
}

/// A **token** of a formula.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A number.
    Number(f64),
    /// A **cell**: a column and a row, counting from nothing.
    Cell { column: usize, row: usize },
    /// A **name**: a function or a direction.
    Name(String),
    /// An operator.
    Op(Op),
    /// The open parenthesis.
    Open,
    /// The close parenthesis.
    Close,
    /// The comma between the arguments of a function.
    Comma,
    /// The colon between the ends of a range.
    Colon,
    /// The end of the formula.
    End,
}

/// The **tokens** of a formula, or why it has none.
fn tokenize(body: &str) -> Result<Vec<Token>, String> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut characters = body.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            ' ' | '\t' | '\n' | '\r' => continue,
            '+' => tokens.push(Token::Op(Op::Plus)),
            '-' => tokens.push(Token::Op(Op::Minus)),
            '*' => tokens.push(Token::Op(Op::Star)),
            '/' => tokens.push(Token::Op(Op::Slash)),
            '^' => tokens.push(Token::Op(Op::Caret)),
            '(' => tokens.push(Token::Open),
            ')' => tokens.push(Token::Close),
            ',' => tokens.push(Token::Comma),
            ':' => tokens.push(Token::Colon),
            '=' => return Err("a formula has one `=` at the front and none inside".to_string()),
            _ if character.is_ascii_digit() => {
                let mut number = String::new();
                number.push(character);
                while let Some(digit) = characters.peek() {
                    if digit.is_ascii_digit() || *digit == '.' {
                        number.push(*digit);
                        characters.next();
                        continue;
                    }
                    break;
                }
                let value = number.parse::<f64>().map_err(|_| format!("`{number}` is not a number"))?;
                if !value.is_finite() {
                    return Err(format!("`{number}` is not a number"));
                }
                tokens.push(Token::Number(value));
            }
            _ if character.is_ascii_alphabetic() => {
                let mut name = String::new();
                name.push(character);
                while let Some(letter) = characters.peek() {
                    if letter.is_ascii_alphanumeric() {
                        name.push(*letter);
                        characters.next();
                        continue;
                    }
                    break;
                }
                // A **cell** is letters and then digits: a function or a
                // direction is letters alone.
                let letters: String =
                    name.chars().take_while(|letter| letter.is_ascii_alphabetic()).collect();
                let digits: String = name.chars().skip(letters.len()).collect();
                if letters.is_empty() || digits.is_empty() {
                    tokens.push(Token::Name(name));
                    continue;
                }
                if !digits.chars().all(|digit| digit.is_ascii_digit()) {
                    return Err(format!("`{name}` is not a cell"));
                }
                let column = column_of(&letters)?;
                let row: usize = digits.parse().map_err(|_| format!("`{digits}` is not a row"))?;
                if row == 0 {
                    return Err("a row counts from one".to_string());
                }
                tokens.push(Token::Cell { column, row: row - 1 });
            }
            _ => return Err(format!("`{character}` is not in a formula")),
        }
    }
    tokens.push(Token::End);
    Ok(tokens)
}

/// The **column** a letter or letters name, counting from nothing.
///
/// `A` is the first column, `Z` the twenty-sixth, and `AA` the
/// twenty-seventh: the columns count in letters.
fn column_of(letters: &str) -> Result<usize, String> {
    let mut column = 0usize;
    for letter in letters.chars() {
        if !letter.is_ascii_alphabetic() {
            return Err(format!("`{letters}` is not a column"));
        }
        column = column * 26 + (letter.to_ascii_uppercase() as usize - 'A' as usize + 1);
    }
    if column == 0 {
        return Err(format!("`{letters}` is not a column"));
    }
    Ok(column - 1)
}

/// The **letter** of a column, counting from nothing: `A` is the
/// first, and `AA` is the twenty-seventh.
fn letter_of(column: usize) -> String {
    let mut letters = Vec::new();
    let mut rest = column + 1;
    while rest > 0 {
        let letter = (rest - 1) % 26;
        letters.push((b'A' + letter as u8) as char);
        rest = (rest - 1) / 26;
    }
    letters.iter().rev().collect()
}

/// A **value** of a formula: a number, or a list of numbers.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    /// A number.
    Number(f64),
    /// A list of numbers.
    List(Vec<f64>),
}

impl Value {
    /// The **numbers** of the value: the number itself, or the numbers
    /// of the list.
    fn numbers(&self) -> Vec<f64> {
        match self {
            Value::Number(number) => vec![*number],
            Value::List(numbers) => numbers.clone(),
        }
    }
}

/// Where a formula is worked out: the table, the cell, and what it has
/// read so far.
struct Here<'a> {
    /// The rows of the table.
    rows: &'a [Vec<Json>],
    /// The row the formula is in.
    row: usize,
    /// The column the formula is in.
    column: usize,
    /// The **formula** that is being worked out.
    own: String,
    /// How many cells have been read.
    visits: std::cell::Cell<usize>,
    /// How many formulas deep the reading is.
    depth: usize,
}

impl Here<'_> {
    /// The **number** a cell holds, if it holds one.
    ///
    /// A cell that holds a **formula** holds the number the formula
    /// gives, and the reading is **bounded**: a formula that reads
    /// itself is refused.
    fn number_at(&self, row: usize, column: usize) -> Result<Option<f64>, String> {
        let visits = self.visits.get() + 1;
        self.visits.set(visits);
        if visits > MAX_FORMULA_CELLS {
            return Err(format!("the formula reads more than {MAX_FORMULA_CELLS} cells"));
        }
        if (row, column) == (self.row, self.column) {
            // The cell's **own** formula is the one being worked out: a
            // formula that reads itself is refused.
            if self.depth >= MAX_FORMULA_CHAIN {
                return Err(format!(
                    "the formula reads itself, and it reads more than {MAX_FORMULA_CHAIN} formulas"
                ));
            }
            let deeper = Here {
                rows: self.rows,
                row,
                column,
                own: self.own.clone(),
                visits: self.visits.clone(),
                depth: self.depth + 1,
            };
            return deeper.number_of(&self.own).map(Some);
        }
        let Some(cells) = self.rows.get(row) else {
            return Err(format!("the table has no row {}", row + 1));
        };
        let Some(cell) = cells.get(column) else {
            return Err(format!("the table has no column {}", letter_of(column)));
        };
        let Some(formula) = formula_of(cell) else {
            return Ok(number_of_cell(cell));
        };
        if self.depth >= MAX_FORMULA_CHAIN {
            return Err(format!("the formula reads more than {MAX_FORMULA_CHAIN} formulas"));
        }
        let deeper = Here {
            rows: self.rows,
            row,
            column,
            own: formula.clone(),
            visits: self.visits.clone(),
            depth: self.depth + 1,
        };
        deeper.number_of(&formula).map(Some)
    }

    /// The **number** a formula gives.
    fn number_of(&self, formula: &str) -> Result<f64, String> {
        let body = formula.trim();
        let body = body.strip_prefix('=').unwrap_or(body);
        if body.is_empty() {
            return Err("a formula says something after the `=`".to_string());
        }
        let tokens = tokenize(body)?;
        let mut parser = Parser { tokens, at: 0, depth: 0 };
        let value = parser.expression(self)?;
        if parser.peek() != &Token::End {
            return Err("there is text after the formula".to_string());
        }
        match value {
            Value::Number(number) => Ok(number),
            Value::List(_) => Err("a range or a direction needs a function, such as SUM".to_string()),
        }
    }

    /// The **numbers** of a **direction**: the first run of them.
    ///
    /// The cells next to the formula's cell are skipped while they
    /// hold no number, and the numbers are taken up to the next cell
    /// that holds none.
    fn run_of(&self, direction: &str) -> Result<Vec<f64>, String> {
        let mut numbers: Vec<f64> = Vec::new();
        let (mut row, mut column) = (self.row, self.column);
        loop {
            let next = match direction {
                "ABOVE" => {
                    if row == 0 {
                        break;
                    }
                    row -= 1;
                    (row, column)
                }
                "BELOW" => {
                    row += 1;
                    if row >= self.rows.len() {
                        break;
                    }
                    (row, column)
                }
                "LEFT" => {
                    if column == 0 {
                        break;
                    }
                    column -= 1;
                    (row, column)
                }
                "RIGHT" => {
                    column += 1;
                    if column >= self.rows.first().map(|row| row.len()).unwrap_or(0) {
                        break;
                    }
                    (row, column)
                }
                _ => return Err(format!("`{direction}` is not a direction")),
            };
            match self.number_at(next.0, next.1)? {
                Some(number) => numbers.push(number),
                None => {
                    if numbers.is_empty() {
                        // The cell holds no number: it is skipped while
                        // the run has not begun.
                        continue;
                    }
                    break;
                }
            }
        }
        Ok(numbers)
    }

    /// The **numbers** of a **range**: the cells between its ends.
    fn range_of(&self, first: (usize, usize), last: (usize, usize)) -> Result<Vec<f64>, String> {
        let (top, bottom) = (first.0.min(last.0), first.0.max(last.0));
        let (left, right) = (first.1.min(last.1), first.1.max(last.1));
        let mut numbers: Vec<f64> = Vec::new();
        for row in top..=bottom {
            for column in left..=right {
                if let Some(number) = self.number_at(row, column)? {
                    numbers.push(number);
                }
            }
        }
        Ok(numbers)
    }
}

/// The **number** a cell holds, if it holds one.
///
/// A cell holds a number, and a cell that holds the **text** of a
/// number holds that number.
fn number_of_cell(cell: &Json) -> Option<f64> {
    match cell {
        Json::Number(number) => number.as_f64().filter(|number| number.is_finite()),
        Json::String(text) => text.trim().parse::<f64>().ok().filter(|number| number.is_finite()),
        _ => None,
    }
}

/// A **parser** of a formula: it reads the formula and works it out as
/// it goes.
struct Parser {
    /// The tokens of the formula.
    tokens: Vec<Token>,
    /// Which token is next.
    at: usize,
    /// How deep the reading is.
    depth: usize,
}

impl Parser {
    /// The **token** that is next.
    fn peek(&self) -> &Token {
        self.tokens.get(self.at).unwrap_or(&Token::End)
    }

    /// The **token** that is next, taken.
    fn take(&mut self) -> Token {
        let token = self.tokens.get(self.at).cloned().unwrap_or(Token::End);
        self.at += 1;
        token
    }

    /// Go **deeper**, and say so if the formula is too deep.
    fn deeper(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_FORMULA_DEPTH {
            return Err(format!("the formula is deeper than {MAX_FORMULA_DEPTH}"));
        }
        Ok(())
    }

    /// An **expression**: terms added and taken away.
    fn expression(&mut self, here: &Here<'_>) -> Result<Value, String> {
        self.deeper()?;
        let mut value = self.term(here)?;
        loop {
            match self.peek() {
                Token::Op(Op::Plus) => {
                    self.take();
                    let right = self.term(here)?;
                    value = Value::Number((number_of(&value)?) + (number_of(&right)?));
                }
                Token::Op(Op::Minus) => {
                    self.take();
                    let right = self.term(here)?;
                    value = Value::Number((number_of(&value)?) - (number_of(&right)?));
                }
                _ => break,
            }
        }
        self.depth -= 1;
        Ok(value)
    }

    /// A **term**: factors multiplied and divided.
    fn term(&mut self, here: &Here<'_>) -> Result<Value, String> {
        let mut value = self.factor(here)?;
        loop {
            match self.peek() {
                Token::Op(Op::Star) => {
                    self.take();
                    let right = self.factor(here)?;
                    value = Value::Number((number_of(&value)?) * (number_of(&right)?));
                }
                Token::Op(Op::Slash) => {
                    self.take();
                    let right = self.factor(here)?;
                    let divisor = number_of(&right)?;
                    if divisor == 0.0 {
                        return Err("a division by zero has no answer".to_string());
                    }
                    value = Value::Number((number_of(&value)?) / divisor);
                }
                _ => break,
            }
        }
        Ok(value)
    }

    /// A **factor**: a number, a cell, a function, or a group.
    fn factor(&mut self, here: &Here<'_>) -> Result<Value, String> {
        let token = self.take();
        self.factor_from(token, here)
    }

    /// A **factor** that has already been taken.
    fn factor_from(&mut self, token: Token, here: &Here<'_>) -> Result<Value, String> {
        match token {
            Token::Number(number) => Ok(Value::Number(number)),
            Token::Op(Op::Minus) => {
                let value = self.factor(here)?;
                Ok(Value::Number(-number_of(&value)?))
            }
            Token::Op(Op::Plus) => self.factor(here),
            Token::Open => {
                let value = self.expression(here)?;
                if self.take() != Token::Close {
                    return Err("a group of brackets is not closed".to_string());
                }
                Ok(value)
            }
            Token::Cell { column, row } => {
                let number = here.number_at(row, column)?;
                Ok(Value::Number(number.unwrap_or(0.0)))
            }
            Token::Name(name) => {
                // A **direction**: `ABOVE`, `LEFT`, `RIGHT`, `BELOW`.
                if matches!(name.as_str(), "ABOVE" | "BELOW" | "LEFT" | "RIGHT") {
                    let numbers = here.run_of(&name)?;
                    return Ok(Value::List(numbers));
                }
                self.function(&name, here)
            }
            Token::End => Err("the formula stops before it is finished".to_string()),
            other => Err(format!("`{other:?}` is not something a formula says")),
        }
    }

    /// A **function**: a name, brackets, and arguments.
    fn function(&mut self, name: &str, here: &Here<'_>) -> Result<Value, String> {
        if self.take() != Token::Open {
            return Err(format!("`{name}` is a function and it needs brackets"));
        }
        let mut arguments: Vec<Value> = Vec::new();
        if self.peek() == &Token::Close {
            return Err(format!("`{name}` needs an argument"));
        }
        loop {
            arguments.push(self.argument(here)?);
            match self.peek() {
                Token::Comma => {
                    self.take();
                }
                _ => break,
            }
        }
        if self.take() != Token::Close {
            return Err(format!("the brackets of `{name}` are not closed"));
        }
        let numbers: Vec<f64> = arguments.iter().flat_map(|argument| argument.numbers()).collect();
        let name = name.to_ascii_uppercase();
        let value = match name.as_str() {
            "SUM" => numbers.iter().sum::<f64>(),
            "PRODUCT" => numbers.iter().product::<f64>(),
            "AVERAGE" => {
                if numbers.is_empty() {
                    return Err("`AVERAGE` has nothing to average".to_string());
                }
                numbers.iter().sum::<f64>() / numbers.len() as f64
            }
            "COUNT" => numbers.len() as f64,
            "MIN" => numbers.iter().copied().fold(f64::INFINITY, f64::min),
            "MAX" => numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            _ => return Err(format!("`{name}` is not a function the tree has")),
        };
        if !value.is_finite() {
            return Err(format!("`{name}` has no answer that is a number"));
        }
        Ok(Value::Number(value))
    }

    /// An **argument** of a function: a cell, a range, or any value.
    fn argument(&mut self, here: &Here<'_>) -> Result<Value, String> {
        let first = self.take();
        let Token::Cell { column, row } = first else {
            return self.factor_from(first, here);
        };
        if self.peek() == &Token::Colon {
            self.take();
            let last = self.take();
            let Token::Cell { column: last_column, row: last_row } = last else {
                return Err("a range ends with a cell".to_string());
            };
            let numbers = here.range_of((row, column), (last_row, last_column))?;
            return Ok(Value::List(numbers));
        }
        Ok(Value::Number(here.number_at(row, column)?.unwrap_or(0.0)))
    }
}

/// The **number** a value is, if it is one number.
fn number_of(value: &Value) -> Result<f64, String> {
    match value {
        Value::Number(number) => Ok(*number),
        Value::List(_) => Err("a range or a direction needs a function, such as SUM".to_string()),
    }
}
