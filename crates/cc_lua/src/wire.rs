//! Plain values as bytes: what scripts pass to the functions of `ctx`, and
//! what they get back.

const NIL: u8 = 0;
const FALSE: u8 = 1;
const TRUE: u8 = 2;
const NUMBER: u8 = 3;
const TEXT: u8 = 4;
const LIST: u8 = 5;
const TABLE: u8 = 6;
const OPAQUE: u8 = 7;

/// A value from a script.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    /// Lua does not promise that text is UTF-8.
    Text(Vec<u8>),
    Table(Vec<(Value, Value)>),
    /// What only the machine can hold, like a function: its type and how it
    /// prints.
    Opaque { kind: String, text: String },
}

impl Value {
    pub fn kind(&self) -> &str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::Text(_) => "string",
            Value::Table(_) => "table",
            Value::Opaque { kind, .. } => kind,
        }
    }
}

/// Values being written.
#[derive(Default)]
pub struct Out(Vec<u8>);

impl Out {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn nil(&mut self) {
        self.0.push(NIL);
    }

    pub fn bool(&mut self, b: bool) {
        self.0.push(if b { TRUE } else { FALSE });
    }

    pub fn number(&mut self, n: f64) {
        self.0.push(NUMBER);
        self.0.extend_from_slice(&n.to_le_bytes());
    }

    pub fn text(&mut self, s: impl AsRef<[u8]>) {
        self.0.push(TEXT);
        self.raw_text(s.as_ref());
    }

    pub fn opaque(&mut self, kind: &str, text: &str) {
        self.0.push(OPAQUE);
        self.raw_text(kind.as_bytes());
        self.raw_text(text.as_bytes());
    }

    /// Values at 1, 2, 3 and so on. As many have to follow as announced.
    pub fn list(&mut self, count: usize) {
        self.0.push(LIST);
        self.raw_count(count);
    }

    /// A table. Exactly `count` keys have to follow, each with its value.
    pub fn table(&mut self, count: usize) {
        self.0.push(TABLE);
        self.raw_count(count);
    }

    /// Like [`Out::table`], when the number of keys is known only at the end:
    /// give this place to [`Out::close_table`] then.
    pub fn open_table(&mut self) -> usize {
        self.table(0);
        self.0.len()
    }

    pub fn close_table(&mut self, place: usize, count: usize) {
        self.0[place - 4..place].copy_from_slice(&(count as u32).to_le_bytes());
    }

    /// Bytes that were written by another `Out`.
    pub fn written(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    fn raw_count(&mut self, count: usize) {
        self.0.extend_from_slice(&(count as u32).to_le_bytes());
    }

    fn raw_text(&mut self, s: &[u8]) {
        self.raw_count(s.len());
        self.0.extend_from_slice(s);
    }
}

/// What the next bytes hold, without what is inside a list or table.
pub enum Next<'a> {
    Nil,
    Bool(bool),
    Number(f64),
    Text(&'a [u8]),
    List(usize),
    Table(usize),
    Opaque(&'a str, &'a str),
}

/// Values being read. Both sides write their own bytes, so bytes that make no
/// sense are a mistake in this file and not of a script.
pub struct In<'a>(pub &'a [u8]);

impl<'a> In<'a> {
    pub fn next(&mut self) -> Option<Next<'a>> {
        let (tag, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(match *tag {
            NIL => Next::Nil,
            FALSE => Next::Bool(false),
            TRUE => Next::Bool(true),
            NUMBER => {
                let (n, rest) = self.0.split_at(8);
                self.0 = rest;
                Next::Number(f64::from_le_bytes(n.try_into().unwrap()))
            }
            TEXT => Next::Text(self.raw_text()),
            LIST => Next::List(self.raw_count()),
            TABLE => Next::Table(self.raw_count()),
            OPAQUE => {
                let (kind, text) = (self.raw_text(), self.raw_text());
                Next::Opaque(str::from_utf8(kind).unwrap_or("?"), str::from_utf8(text).unwrap_or("?"))
            }
            other => unreachable!("no value begins with {other}"),
        })
    }

    pub fn value(&mut self) -> Option<Value> {
        Some(match self.next()? {
            Next::Nil => Value::Nil,
            Next::Bool(b) => Value::Bool(b),
            Next::Number(n) => Value::Number(n),
            Next::Text(s) => Value::Text(s.to_vec()),
            Next::List(count) => {
                Value::Table((1..=count).map_while(|i| Some((Value::Number(i as f64), self.value()?))).collect())
            }
            Next::Table(count) => {
                Value::Table((0..count).map_while(|_| Some((self.value()?, self.value()?))).collect())
            }
            Next::Opaque(kind, text) => Value::Opaque { kind: kind.into(), text: text.into() },
        })
    }

    fn raw_count(&mut self) -> usize {
        let (n, rest) = self.0.split_at(4);
        self.0 = rest;
        u32::from_le_bytes(n.try_into().unwrap()) as usize
    }

    fn raw_text(&mut self) -> &'a [u8] {
        let len = self.raw_count();
        let (s, rest) = self.0.split_at(len);
        self.0 = rest;
        s
    }
}
