use plugins::prelude::*;

#[derive(Debug, Default)]
pub struct Changes(Vec<LookPart>);

impl Changes {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn note(&mut self, before: &Look, after: &Look) {
        if before == after {
            return;
        }
        for &part in LookPart::ALL {
            if before.garment(part) != after.garment(part) && !self.0.contains(&part) {
                self.0.push(part);
            }
        }
    }

    pub fn over(&self, tried: &Look, now: &Look) -> Look {
        if tried.gender != now.gender {
            return tried.clone();
        }
        let mut look = now.clone();
        look.take_from(tried, &self.0);
        look
    }
}
