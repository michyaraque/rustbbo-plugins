pub struct Reader<'a> {
    body: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub const fn new(body: &'a [u8]) -> Self {
        Self { body, at: 0 }
    }

    pub fn whole(&self) -> &'a [u8] {
        self.body
    }

    pub const fn at(&self) -> usize {
        self.at
    }

    pub const fn is_over(&self) -> bool {
        self.at >= self.body.len()
    }

    pub fn since(&self, start: usize) -> &'a [u8] {
        self.body.get(start..self.at).unwrap_or_default()
    }

    pub fn skip(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.body.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    pub fn byte(&mut self) -> Option<u8> {
        self.skip(1).map(|bytes| bytes[0])
    }

    pub fn flag(&mut self) -> Option<bool> {
        self.byte().map(|byte| byte != 0)
    }

    pub fn short(&mut self) -> Option<i16> {
        self.skip(2)?.try_into().ok().map(i16::from_be_bytes)
    }

    pub fn int(&mut self) -> Option<i32> {
        self.skip(4)?.try_into().ok().map(i32::from_be_bytes)
    }

    pub fn ints<const N: usize>(&mut self) -> Option<[i32; N]> {
        let mut all = [0; N];
        for one in &mut all {
            *one = self.int()?;
        }
        Some(all)
    }

    pub fn count(&mut self) -> Option<i32> {
        self.int().map(|count| count.max(0))
    }

    pub fn text(&mut self) -> Option<Box<str>> {
        let length = u16::from_be_bytes(self.skip(2)?.try_into().ok()?);
        self.skip(length.into()).map(|bytes| String::from_utf8_lossy(bytes).into())
    }

    pub fn pass_text(&mut self) -> Option<()> {
        let length = u16::from_be_bytes(self.skip(2)?.try_into().ok()?);
        self.skip(length.into()).map(|_| ())
    }

    pub fn number_in_text(&mut self) -> Option<i32> {
        self.text()?.trim().parse().ok()
    }
}

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn of(length: usize) -> Self {
        Self(Vec::with_capacity(length))
    }

    pub fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.0.extend_from_slice(bytes);
        self
    }

    pub fn flag(&mut self, is_on: bool) -> &mut Self {
        self.0.push(u8::from(is_on));
        self
    }

    pub fn byte(&mut self, byte: u8) -> &mut Self {
        self.0.push(byte);
        self
    }

    pub fn short(&mut self, number: i16) -> &mut Self {
        self.raw(&number.to_be_bytes())
    }

    pub fn int(&mut self, number: i32) -> &mut Self {
        self.raw(&number.to_be_bytes())
    }

    pub fn ints(&mut self, numbers: &[i32]) -> &mut Self {
        for &number in numbers {
            self.int(number);
        }
        self
    }

    pub fn text(&mut self, text: &str) -> &mut Self {
        let length = text.floor_char_boundary(text.len().min(u16::MAX.into()));
        self.raw(&(length as u16).to_be_bytes()).raw(&text.as_bytes()[..length])
    }

    pub fn done(self) -> Vec<u8> {
        self.0
    }
}
