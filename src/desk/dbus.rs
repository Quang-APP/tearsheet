//! A small D-Bus client: enough to ask a service something, and to be the tray icon.
//!
//! The usual library would add more to the app than everything in this folder together.

use std::{
    collections::VecDeque,
    io::{self, Read as _, Write as _},
    os::{fd::AsRawFd as _, linux::net::SocketAddrExt as _, unix::net::{SocketAddr, UnixStream}},
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Byte(u8),
    Bool(bool),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F64(f64),
    Str(String),
    Path(String),
    Signature(String),
    /// The type of its elements, then the elements.
    Array(String, Vec<Value>),
    Struct(Vec<Value>),
    /// Only inside an array.
    Entry(Box<(Value, Value)>),
    Variant(Box<Value>),
}

impl Value {
    pub fn text(text: impl Into<String>) -> Self {
        Value::Str(text.into())
    }

    pub fn variant(self) -> Self {
        Value::Variant(Box::new(self))
    }

    /// A dictionary of names and variants, `a{sv}`.
    pub fn table(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Self {
        Value::Array(
            "{sv}".into(),
            entries
                .into_iter()
                .map(|(key, value)| Value::Entry(Box::new((Value::text(key), value.variant()))))
                .collect(),
        )
    }

    fn signature(&self) -> String {
        match self {
            Value::Byte(_) => "y".into(),
            Value::Bool(_) => "b".into(),
            Value::I16(_) => "n".into(),
            Value::U16(_) => "q".into(),
            Value::I32(_) => "i".into(),
            Value::U32(_) => "u".into(),
            Value::I64(_) => "x".into(),
            Value::U64(_) => "t".into(),
            Value::F64(_) => "d".into(),
            Value::Str(_) => "s".into(),
            Value::Path(_) => "o".into(),
            Value::Signature(_) => "g".into(),
            Value::Array(kind, _) => format!("a{kind}"),
            Value::Struct(fields) => {
                format!("({})", fields.iter().map(Value::signature).collect::<String>())
            }
            Value::Entry(pair) => format!("{{{}{}}}", pair.0.signature(), pair.1.signature()),
            Value::Variant(_) => "v".into(),
        }
    }

    /// What is inside a variant, or the value itself.
    pub fn inner(&self) -> &Value {
        match self {
            Value::Variant(value) => value.inner(),
            value => value,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self.inner() {
            Value::Str(text) | Value::Path(text) | Value::Signature(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self.inner() {
            Value::Bool(on) => Some(*on),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        Some(match self.inner() {
            Value::Byte(n) => f64::from(*n),
            Value::I16(n) => f64::from(*n),
            Value::U16(n) => f64::from(*n),
            Value::I32(n) => f64::from(*n),
            Value::U32(n) => f64::from(*n),
            Value::I64(n) => *n as f64,
            Value::U64(n) => *n as f64,
            Value::F64(n) => *n,
            _ => return None,
        })
    }

    pub fn items(&self) -> &[Value] {
        match self.inner() {
            Value::Array(_, items) | Value::Struct(items) => items,
            _ => &[],
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&Value, &Value)> {
        self.items().iter().filter_map(|item| match item {
            Value::Entry(pair) => Some((&pair.0, &pair.1)),
            _ => None,
        })
    }

    /// Looks a name up in a dictionary.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.entries().find(|(key, _)| key.as_str() == Some(name)).map(|(_, value)| value.inner())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Call,
    Return,
    Error,
    Signal,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub kind: Kind,
    pub serial: u32,
    wants_no_reply: bool,
    pub reply_to: Option<u32>,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub sender: String,
    pub body: Vec<Value>,
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn align(&mut self, to: usize) {
        while !self.bytes.len().is_multiple_of(to) {
            self.bytes.push(0);
        }
    }

    fn u32(&mut self, n: u32) {
        self.align(4);
        self.bytes.extend(n.to_le_bytes());
    }

    fn put(&mut self, value: &Value) {
        match value {
            Value::Byte(n) => self.bytes.push(*n),
            Value::Bool(on) => self.u32(u32::from(*on)),
            Value::I16(n) => {
                self.align(2);
                self.bytes.extend(n.to_le_bytes());
            }
            Value::U16(n) => {
                self.align(2);
                self.bytes.extend(n.to_le_bytes());
            }
            Value::I32(n) => self.u32(*n as u32),
            Value::U32(n) => self.u32(*n),
            Value::I64(n) => {
                self.align(8);
                self.bytes.extend(n.to_le_bytes());
            }
            Value::U64(n) => {
                self.align(8);
                self.bytes.extend(n.to_le_bytes());
            }
            Value::F64(n) => {
                self.align(8);
                self.bytes.extend(n.to_le_bytes());
            }
            Value::Str(text) | Value::Path(text) => {
                self.u32(text.len() as u32);
                self.bytes.extend(text.as_bytes());
                self.bytes.push(0);
            }
            Value::Signature(text) => {
                self.bytes.push(text.len() as u8);
                self.bytes.extend(text.as_bytes());
                self.bytes.push(0);
            }
            Value::Array(kind, items) => {
                self.u32(0);
                let length_at = self.bytes.len() - 4;
                self.align(alignment(kind.as_bytes().first().copied().unwrap_or(b'y')));
                let start = self.bytes.len();
                for item in items {
                    self.put(item);
                }
                let length = (self.bytes.len() - start) as u32;
                self.bytes[length_at..length_at + 4].copy_from_slice(&length.to_le_bytes());
            }
            Value::Struct(fields) => {
                self.align(8);
                for field in fields {
                    self.put(field);
                }
            }
            Value::Entry(pair) => {
                self.align(8);
                self.put(&pair.0);
                self.put(&pair.1);
            }
            Value::Variant(value) => {
                self.put(&Value::Signature(value.signature()));
                self.put(value);
            }
        }
    }
}

fn alignment(kind: u8) -> usize {
    match kind {
        b'n' | b'q' => 2,
        b'b' | b'i' | b'u' | b's' | b'o' | b'a' => 4,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 1,
    }
}

/// How many bytes of `signature` the first type in it takes.
fn first_type(signature: &[u8]) -> Option<usize> {
    match signature.first()? {
        b'a' => Some(1 + first_type(&signature[1..])?),
        open @ (b'(' | b'{') => {
            let close = if *open == b'(' { b')' } else { b'}' };
            let mut at = 1;
            while *signature.get(at)? != close {
                at += first_type(&signature[at..])?;
            }
            Some(at + 1)
        }
        _ => Some(1),
    }
}

/// Reads what another program sent, so every length is checked. `None` means it makes no sense.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    big_endian: bool,
}

impl<'a> Reader<'a> {
    fn align(&mut self, to: usize) {
        self.at = self.at.next_multiple_of(to);
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.align(N);
        let mut bytes: [u8; N] = self.bytes.get(self.at..self.at + N)?.try_into().ok()?;
        self.at += N;
        if self.big_endian {
            bytes.reverse();
        }
        Some(bytes)
    }

    fn text(&mut self, length: usize) -> Option<String> {
        let bytes = self.bytes.get(self.at..self.at.checked_add(length)?)?;
        self.at += length + 1;
        String::from_utf8(bytes.to_vec()).ok()
    }

    fn get(&mut self, kind: &'a [u8], depth: usize) -> Option<Value> {
        if depth > 32 {
            return None;
        }
        Some(match kind.first()? {
            b'y' => Value::Byte(self.take::<1>()?[0]),
            b'b' => Value::Bool(u32::from_le_bytes(self.take()?) != 0),
            b'n' => Value::I16(i16::from_le_bytes(self.take()?)),
            b'q' => Value::U16(u16::from_le_bytes(self.take()?)),
            b'i' => Value::I32(i32::from_le_bytes(self.take()?)),
            b'u' | b'h' => Value::U32(u32::from_le_bytes(self.take()?)),
            b'x' => Value::I64(i64::from_le_bytes(self.take()?)),
            b't' => Value::U64(u64::from_le_bytes(self.take()?)),
            b'd' => Value::F64(f64::from_le_bytes(self.take()?)),
            b's' | b'o' => {
                let length = u32::from_le_bytes(self.take()?) as usize;
                let text = self.text(length)?;
                if kind[0] == b's' { Value::Str(text) } else { Value::Path(text) }
            }
            b'g' => {
                let length = self.take::<1>()?[0] as usize;
                Value::Signature(self.text(length)?)
            }
            b'a' => {
                let length = u32::from_le_bytes(self.take()?) as usize;
                let inner = &kind[1..];
                self.align(alignment(*inner.first()?));
                let end = self.at.checked_add(length).filter(|end| *end <= self.bytes.len())?;
                let mut items = Vec::new();
                while self.at < end {
                    items.push(self.get(inner, depth + 1)?);
                }
                let own = &inner[..first_type(inner)?];
                Value::Array(String::from_utf8(own.to_vec()).ok()?, items)
            }
            b'(' | b'{' => {
                self.align(8);
                let mut fields = Vec::new();
                let mut rest = &kind[1..];
                while !matches!(rest.first()?, b')' | b'}') {
                    fields.push(self.get(rest, depth + 1)?);
                    rest = &rest[first_type(rest)?..];
                }
                if kind[0] == b'(' {
                    Value::Struct(fields)
                } else {
                    let value = fields.pop()?;
                    Value::Entry(Box::new((fields.pop()?, value)))
                }
            }
            b'v' => {
                let length = self.take::<1>()?[0] as usize;
                let kind = self.text(length)?;
                let mut inner = Reader { bytes: self.bytes, at: self.at, big_endian: self.big_endian };
                let value = inner.get(kind.as_bytes(), depth + 1)?;
                self.at = inner.at;
                Value::Variant(Box::new(value))
            }
            _ => return None,
        })
    }
}

/// The parts of a message besides its body.
struct Head<'a> {
    kind: Kind,
    serial: u32,
    reply_to: Option<u32>,
    to: &'a str,
    path: &'a str,
    interface: &'a str,
    member: &'a str,
    error: &'a str,
}

fn encode(head: &Head, body: &[Value]) -> Vec<u8> {
    let mut content = Writer::default();
    for value in body {
        content.put(value);
    }
    let signature: String = body.iter().map(Value::signature).collect();
    let mut fields = Vec::new();
    let mut field = |code: u8, value: Value| {
        fields.push(Value::Struct(vec![Value::Byte(code), value.variant()]));
    };
    if !head.path.is_empty() {
        field(1, Value::Path(head.path.into()));
    }
    for (code, text) in [(2, head.interface), (3, head.member), (4, head.error), (6, head.to)] {
        if !text.is_empty() {
            field(code, Value::text(text));
        }
    }
    if let Some(serial) = head.reply_to {
        field(5, Value::U32(serial));
    }
    if !signature.is_empty() {
        field(8, Value::Signature(signature));
    }
    let kind = match head.kind {
        Kind::Call => 1,
        Kind::Return => 2,
        Kind::Error => 3,
        Kind::Signal => 4,
    };
    let mut message = Writer::default();
    message.bytes.extend([b'l', kind, 0, 1]);
    message.u32(content.bytes.len() as u32);
    message.u32(head.serial);
    message.put(&Value::Array("(yv)".into(), fields));
    message.align(8);
    message.bytes.extend(content.bytes);
    message.bytes
}

/// How long the message that starts here is, once its first 16 bytes are in.
fn length(bytes: &[u8]) -> Option<usize> {
    let number = |at: usize| {
        let four: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
        (if bytes[0] == b'B' { u32::from_be_bytes(four) } else { u32::from_le_bytes(four) }) as usize
    };
    if bytes.len() < 16 {
        return None;
    }
    Some((16 + number(12)).next_multiple_of(8) + number(4))
}

fn decode(bytes: &[u8]) -> Option<Message> {
    let big_endian = bytes[0] == b'B';
    let mut reader = Reader { bytes, at: 4, big_endian };
    let _body = reader.take::<4>()?;
    let serial = u32::from_le_bytes(reader.take()?);
    let fields = reader.get(b"a(yv)", 0)?;
    reader.align(8);
    let mut message = Message {
        kind: match bytes[1] {
            1 => Kind::Call,
            2 => Kind::Return,
            3 => Kind::Error,
            4 => Kind::Signal,
            _ => return None,
        },
        serial,
        wants_no_reply: bytes[2] & 1 != 0,
        reply_to: None,
        path: String::new(),
        interface: String::new(),
        member: String::new(),
        sender: String::new(),
        body: Vec::new(),
    };
    let mut signature = String::new();
    for field in fields.items() {
        let [Value::Byte(code), value] = field.items() else {
            continue;
        };
        let text = value.as_str().unwrap_or_default().to_string();
        match code {
            1 => message.path = text,
            2 => message.interface = text,
            3 | 4 => message.member = text,
            5 => message.reply_to = value.as_f64().map(|serial| serial as u32),
            7 => message.sender = text,
            8 => signature = text,
            _ => {}
        }
    }
    let mut body = Reader { bytes: bytes.get(reader.at..)?, at: 0, big_endian };
    let mut rest = signature.as_bytes();
    while !rest.is_empty() {
        let value = body.get(rest, 0)?;
        message.body.push(value);
        rest = &rest[first_type(rest)?..];
    }
    Some(message)
}

pub struct Bus {
    stream: UnixStream,
    serial: u32,
    input: Vec<u8>,
    waiting: VecDeque<Message>,
}

const PATIENCE: Duration = Duration::from_secs(5);

impl Bus {
    pub fn session() -> io::Result<Self> {
        let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| {
            // SAFETY: getuid has no preconditions.
            format!("unix:path=/run/user/{}/bus", unsafe { libc::getuid() })
        });
        Self::connect(&address)
    }

    pub fn system() -> io::Result<Self> {
        let address = std::env::var("DBUS_SYSTEM_BUS_ADDRESS")
            .unwrap_or_else(|_| "unix:path=/run/dbus/system_bus_socket".into());
        Self::connect(&address)
    }

    fn connect(addresses: &str) -> io::Result<Self> {
        let mut last = io::Error::other("There is no message bus here");
        for address in addresses.split(';') {
            match open(address) {
                Ok(stream) => return Self::greet(stream),
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    fn greet(mut stream: UnixStream) -> io::Result<Self> {
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        // SAFETY: geteuid has no preconditions.
        let user: String = unsafe { libc::geteuid() }
            .to_string()
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        stream.write_all(format!("\0AUTH EXTERNAL {user}\r\n").as_bytes())?;
        let mut answer = Vec::new();
        let mut byte = [0];
        while !answer.ends_with(b"\r\n") && answer.len() < 512 {
            stream.read_exact(&mut byte)?;
            answer.push(byte[0]);
        }
        if !answer.starts_with(b"OK") {
            return Err(io::Error::other("The message bus turned Strata away"));
        }
        stream.write_all(b"BEGIN\r\n")?;
        let mut bus = Bus { stream, serial: 0, input: Vec::new(), waiting: VecDeque::new() };
        bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", &[])?;
        Ok(bus)
    }

    fn send(&mut self, mut head: Head, body: &[Value]) -> io::Result<u32> {
        self.serial += 1;
        head.serial = self.serial;
        self.stream.write_all(&encode(&head, body))?;
        Ok(self.serial)
    }

    /// Asks a service something and waits for its answer.
    pub fn call(
        &mut self,
        to: &str,
        path: &str,
        interface: &str,
        member: &str,
        body: &[Value],
    ) -> io::Result<Vec<Value>> {
        let head = Head {
            kind: Kind::Call,
            serial: 0,
            reply_to: None,
            to,
            path,
            interface,
            member,
            error: "",
        };
        let serial = self.send(head, body)?;
        let until = Instant::now() + PATIENCE;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let Some(message) = self.read(left)? else {
                return Err(io::ErrorKind::TimedOut.into());
            };
            if message.reply_to != Some(serial) {
                // Calls keep for later. Nothing is lost while waiting.
                self.waiting.push_back(message);
            } else if message.kind == Kind::Error {
                let text = message.body.first().and_then(Value::as_str).unwrap_or(&message.member);
                return Err(io::Error::other(text.to_string()));
            } else {
                return Ok(message.body);
            }
        }
    }

    pub fn emit(&mut self, path: &str, interface: &str, member: &str, body: &[Value]) -> io::Result<()> {
        let head = Head {
            kind: Kind::Signal,
            serial: 0,
            reply_to: None,
            to: "",
            path,
            interface,
            member,
            error: "",
        };
        self.send(head, body).map(drop)
    }

    /// Answers a call. `None` says there is no such thing.
    pub fn answer(&mut self, call: &Message, body: Option<&[Value]>) -> io::Result<()> {
        if call.wants_no_reply {
            return Ok(());
        }
        let (kind, error) = match body {
            Some(_) => (Kind::Return, ""),
            None => (Kind::Error, "org.freedesktop.DBus.Error.UnknownMethod"),
        };
        let head = Head {
            kind,
            serial: 0,
            reply_to: Some(call.serial),
            to: &call.sender,
            path: "",
            interface: "",
            member: "",
            error,
        };
        self.send(head, body.unwrap_or_default()).map(drop)
    }

    /// The next message that isn't an answer, or `None` when `patience` ran out.
    pub fn next(&mut self, patience: Duration) -> io::Result<Option<Message>> {
        if let Some(message) = self.waiting.pop_front() {
            return Ok(Some(message));
        }
        self.read(patience)
    }

    fn read(&mut self, patience: Duration) -> io::Result<Option<Message>> {
        let until = Instant::now() + patience;
        loop {
            if let Some(length) = length(&self.input) {
                // The limit in the specification.
                if length > 128 << 20 {
                    return Err(io::Error::other("The message bus sent nonsense"));
                }
                if self.input.len() >= length {
                    let bytes: Vec<u8> = self.input.drain(..length).collect();
                    if let Some(message) = decode(&bytes) {
                        return Ok(Some(message));
                    }
                    continue;
                }
            }
            let left = until.saturating_duration_since(Instant::now());
            let mut poll = libc::pollfd {
                fd: self.stream.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid entry, and the descriptor is open.
            let ready = unsafe { libc::poll(&mut poll, 1, left.as_millis().min(1 << 30) as i32) };
            if ready == 0 {
                return Ok(None);
            }
            if ready < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
            let mut chunk = [0; 4096];
            match self.stream.read(&mut chunk)? {
                0 => return Err(io::ErrorKind::ConnectionReset.into()),
                read => self.input.extend_from_slice(&chunk[..read]),
            }
        }
    }
}

fn open(address: &str) -> io::Result<UnixStream> {
    let options = address
        .strip_prefix("unix:")
        .ok_or_else(|| io::Error::other("The message bus isn't on this computer"))?;
    for option in options.split(',') {
        match option.split_once('=') {
            Some(("path", path)) => return UnixStream::connect(path),
            Some(("abstract", name)) => {
                return UnixStream::connect_addr(&SocketAddr::from_abstract_name(name)?);
            }
            _ => {}
        }
    }
    Err(io::Error::other("The address of the message bus makes no sense"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_a_round_trip() {
        let body = vec![
            Value::Byte(7),
            Value::Bool(true),
            Value::I16(-2),
            Value::I64(-5),
            Value::F64(0.5),
            Value::text("chào"),
            Value::table([("a", Value::U32(1)), ("b", Value::Array("y".into(), vec![Value::Byte(1)]))]),
            Value::Array("(iiay)".into(), vec![]),
            Value::Struct(vec![Value::I32(-1), Value::Path("/x".into()), Value::table([])]),
        ];
        let head = Head {
            kind: Kind::Call,
            serial: 9,
            reply_to: None,
            to: "org.example",
            path: "/org/example",
            interface: "org.example.Thing",
            member: "Do",
            error: "",
        };
        let bytes = encode(&head, &body);
        assert_eq!(length(&bytes), Some(bytes.len()));
        let message = decode(&bytes).unwrap();
        assert_eq!(message.body, body);
        assert_eq!((message.serial, message.member.as_str()), (9, "Do"));
        assert_eq!(message.body[6].get("a").and_then(Value::as_f64), Some(1.0));
        // Cut short or scrambled, it is turned down and nothing breaks.
        for ix in 16..bytes.len() {
            let _ = decode(&bytes[..ix]);
            let mut wrong = bytes.clone();
            wrong[ix] ^= 0xff;
            let _ = decode(&wrong);
        }
    }

    /// Against the real thing, where there is one.
    #[test]
    fn asks_a_running_bus() {
        let Ok(mut bus) = Bus::session() else {
            return;
        };
        let names = bus
            .call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", &[])
            .unwrap();
        assert!(names[0].items().iter().any(|name| name.as_str() == Some("org.freedesktop.DBus")));
        let wrong = bus.call("org.freedesktop.DBus", "/", "org.freedesktop.DBus", "Nonsense", &[]);
        assert!(wrong.is_err());
        assert!(bus.next(Duration::from_millis(50)).unwrap().is_some(), "NameAcquired");
    }
}
