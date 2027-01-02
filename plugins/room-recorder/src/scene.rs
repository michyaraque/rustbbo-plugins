use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use plugins::packets::Incoming;

use crate::things::{self, Floor, Status, Unit, Wall, at_rest};
use crate::wire::{Reader, Writer};

pub type Message = (Incoming, Vec<u8>);
type Shared<K, V> = Rc<BTreeMap<K, V>>;
type Owners = BTreeMap<i32, Box<str>>;

const LONGEST: usize = 15 << 10;
const NOBODY: i32 = -1;
const OF_A_FURNI: usize = 48;
const OF_A_UNIT: usize = 24;
const LABEL: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Who {
    Furni(i32),
    Unit(i32),
}

impl Who {
    const fn id(self) -> i32 {
        match self {
            Self::Furni(id) | Self::Unit(id) => id,
        }
    }
}

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub room: i32,
    ready: Rc<[u8]>,
    properties: BTreeMap<Box<str>, Rc<[u8]>>,
    heights: Rc<Vec<u8>>,
    plan: Rc<[u8]>,
    shape: Rc<[u8]>,
    areas: BTreeMap<i32, Rc<[u8]>>,
    owners: Rc<Owners>,
    floor: Shared<i32, Floor>,
    wall: Shared<i32, Rc<Wall>>,
    pub units: BTreeMap<i32, Rc<Unit>>,
    labels: Shared<i32, Rc<[u8]>>,
    veils: BTreeMap<Who, [i32; 2]>,
    glows: BTreeMap<Who, [i32; 4]>,
    gauges: BTreeMap<i32, Rc<[u8]>>,
    levels: BTreeMap<Box<str>, Rc<[u8]>>,
}

fn changed<'a, K: Ord, V: PartialEq>(from: &'a BTreeMap<K, V>, to: &'a BTreeMap<K, V>) -> impl Iterator<Item = (&'a K, &'a V)> {
    let mut old = from.iter().peekable();
    to.iter().filter(move |(key, now)| {
        while old.next_if(|(before, _)| before < key).is_some() {}
        !old.next_if(|(before, _)| before == key).is_some_and(|(_, before)| before == *now)
    })
}

fn gone<'a, K: Ord, V>(from: &'a BTreeMap<K, V>, to: &'a BTreeMap<K, V>) -> impl Iterator<Item = &'a K> {
    let mut new = to.keys().peekable();
    from.keys().filter(move |key| {
        while new.next_if(|now| now < key).is_some() {}
        new.next_if(|now| now == key).is_none()
    })
}

struct Pile<'a> {
    name: Incoming,
    owners: Option<&'a Owners>,
    named: BTreeSet<i32>,
    count: i32,
    body: Vec<u8>,
    size: usize,
}

impl<'a> Pile<'a> {
    const fn of(name: Incoming, owners: Option<&'a Owners>) -> Self {
        Self { name, owners, named: BTreeSet::new(), count: 0, body: Vec::new(), size: 0 }
    }

    fn add(&mut self, owner: i32, record: &[u8], out: &mut Vec<Message>) {
        if self.size + record.len() > LONGEST {
            self.close(out);
        }
        if let Some(owners) = self.owners
            && !self.named.contains(&owner)
            && let Some(name) = owners.get(&owner)
        {
            self.named.insert(owner);
            self.size += name.len() + 6;
        }
        self.body.extend_from_slice(record);
        self.size += record.len();
        self.count += 1;
    }

    fn close(&mut self, out: &mut Vec<Message>) {
        if self.count == 0 {
            return;
        }
        let mut w = Writer::default();
        if let Some(owners) = self.owners {
            w.int(self.named.len() as i32);
            for id in std::mem::take(&mut self.named) {
                w.int(id).text(owners.get(&id).map_or("", |name| name));
            }
        }
        w.int(self.count).raw(&self.body);
        out.push((self.name, w.done()));
        self.body.clear();
        (self.count, self.size) = (0, 0);
    }
}

fn remove_many(name: Incoming, ids: &[i32], out: &mut Vec<Message>) {
    for some in ids.chunks(LONGEST / 4) {
        let mut w = Writer::default();
        w.int(some.len() as i32).ints(some).int(NOBODY).flag(false);
        out.push((name, w.done()));
    }
}

fn who(name: Incoming, id: i32) -> Who {
    match name {
        Incoming::WiredUserTransparency | Incoming::WiredUserHighlight | Incoming::WiredUserVisualizationState => Who::Unit(id),
        _ => Who::Furni(id),
    }
}

fn touched(name: Incoming, r: &mut Reader) -> Option<Vec<Who>> {
    (0..r.count()?).map(|_| r.int().map(|id| who(name, id))).collect()
}

fn read_veil(r: &mut Reader) -> Option<[i32; 2]> {
    let veil = [r.int()?, i32::from(r.flag()?)];
    r.int()?;
    Some(veil)
}

fn read_glow(r: &mut Reader) -> Option<[i32; 4]> {
    let [kind, strength, color, animation, _] = r.ints()?;
    Some([kind, strength, color, animation])
}

fn wear<V: Default + PartialEq>(looks: &mut BTreeMap<Who, V>, who: Who, look: V) {
    if look == V::default() {
        looks.remove(&who);
    } else {
        looks.insert(who, look);
    }
}

fn pass_extra(r: &mut Reader) -> Option<()> {
    for _ in 0..r.count()? {
        r.pass_text()?;
        r.pass_text()?;
    }
    Some(())
}

fn pass_optional(r: &mut Reader) -> Option<()> {
    if r.flag()? {
        r.int()?;
    }
    Some(())
}

impl Scene {
    pub const fn is_empty(&self) -> bool {
        self.room == 0
    }

    pub fn move_to(&mut self, here: &Self) {
        if !here.is_empty() {
            (self.room, self.ready) = (here.room, Rc::clone(&here.ready));
        }
    }

    pub fn weight_after(&self, before: Option<&Self>) -> usize {
        let is_new = before.is_none_or(|before| !Rc::ptr_eq(&before.floor, &self.floor));
        self.units.len() * OF_A_UNIT + if is_new { self.floor.len() * OF_A_FURNI } else { 0 }
    }

    fn change_floor(&mut self, id: i32, change: impl FnOnce(&mut Floor)) {
        if let Some(furni) = Rc::make_mut(&mut self.floor).get_mut(&id) {
            change(furni);
        }
    }

    fn change_wall(&mut self, id: i32, change: impl FnOnce(&mut Wall)) {
        if let Some(item) = Rc::make_mut(&mut self.wall).get_mut(&id) {
            change(Rc::make_mut(item));
        }
    }

    fn change_unit(&mut self, index: i32, change: impl FnOnce(&mut Unit)) {
        if let Some(unit) = self.units.get_mut(&index) {
            change(Rc::make_mut(unit));
        }
    }

    fn remove_floor(&mut self, id: i32) {
        Rc::make_mut(&mut self.floor).remove(&id);
        if self.labels.contains_key(&id) {
            Rc::make_mut(&mut self.labels).remove(&id);
        }
        self.veils.remove(&Who::Furni(id));
        self.glows.remove(&Who::Furni(id));
    }

    fn name_owners(&mut self, r: &mut Reader) -> Option<()> {
        for _ in 0..r.count()? {
            let (id, name) = (r.int()?, r.text()?);
            self.name_owner(id, name);
        }
        Some(())
    }

    fn name_owner(&mut self, id: i32, name: Box<str>) {
        if self.owners.get(&id) != Some(&name) {
            Rc::make_mut(&mut self.owners).insert(id, name);
        }
    }

    pub fn apply(&mut self, name: Incoming, body: &[u8]) -> Option<()> {
        let r = &mut Reader::new(body);
        match name {
            Incoming::RoomReady => {
                r.pass_text()?;
                *self = Self { room: r.int()?, ready: body.into(), ..Self::default() };
            }
            Incoming::CloseConnection => *self = Self::default(),
            Incoming::RoomProperty
            | Incoming::HeightMap
            | Incoming::HeightMapUpdate
            | Incoming::FloorHeightMap
            | Incoming::RoomVisualizationSettings
            | Incoming::AreaHide => self.apply_to_walls(name, body, r)?,
            Incoming::Objects
            | Incoming::ObjectAdd
            | Incoming::ObjectUpdate
            | Incoming::ObjectRemove
            | Incoming::ObjectRemoveMultiple
            | Incoming::ObjectDataUpdate
            | Incoming::ObjectsDataUpdate
            | Incoming::OneWayDoorStatus
            | Incoming::DiceValue
            | Incoming::FurniRecolorUpdate => self.apply_to_floor(name, r)?,
            Incoming::Items
            | Incoming::ItemAdd
            | Incoming::ItemUpdate
            | Incoming::ItemRemove
            | Incoming::ItemRemoveMultiple
            | Incoming::ItemStateUpdate
            | Incoming::ItemsStateUpdate => self.apply_to_wall(name, r)?,
            Incoming::SlideObjectBundle => self.slide(r)?,
            Incoming::WiredMovements => self.follow_wired(r)?,
            Incoming::Users => {
                for _ in 0..r.count()? {
                    let (index, unit) = Unit::read(r)?;
                    self.units.insert(index, Rc::new(unit));
                }
            }
            Incoming::UserUpdate => {
                for _ in 0..r.count()? {
                    let (index, status) = Status::read(r)?;
                    self.change_unit(index, |unit| unit.status = status);
                }
            }
            Incoming::UserRemove => {
                let index = r.number_in_text()?;
                self.units.remove(&index);
                self.veils.remove(&Who::Unit(index));
                self.glows.remove(&Who::Unit(index));
            }
            Incoming::Dance
            | Incoming::AvatarEffect
            | Incoming::CarryObject
            | Incoming::Sleep
            | Incoming::UserTyping
            | Incoming::UserChange
            | Incoming::FavoriteMembershipUpdate
            | Incoming::PetFigureUpdate
            | Incoming::PetStatusUpdate
            | Incoming::PetLevelUpdate => {
                let index = r.int()?;
                let figure = if name == Incoming::UserChange { r.text() } else { None };
                self.change_unit(index, |unit| {
                    if let Some(figure) = figure {
                        unit.figure = figure.into();
                    }
                    if at_rest(name, index).is_some_and(|rest| rest == body) {
                        unit.marks.remove(&name);
                    } else {
                        unit.marks.insert(name, body.into());
                    }
                });
            }
            _ => self.apply_to_effects(name, r)?,
        }
        Some(())
    }

    fn apply_to_walls(&mut self, name: Incoming, body: &[u8], r: &mut Reader) -> Option<()> {
        match name {
            Incoming::RoomProperty => _ = self.properties.insert(r.text()?, body.into()),
            Incoming::HeightMap => self.heights = Rc::new(body.to_vec()),
            Incoming::HeightMapUpdate => self.raise(r)?,
            Incoming::FloorHeightMap => self.plan = body.into(),
            Incoming::RoomVisualizationSettings => self.shape = body.into(),
            _ => {
                let id = r.int()?;
                if r.flag()? {
                    self.areas.insert(id, body.into());
                } else {
                    self.areas.remove(&id);
                }
            }
        }
        Some(())
    }

    fn apply_to_floor(&mut self, name: Incoming, r: &mut Reader) -> Option<()> {
        match name {
            Incoming::Objects => {
                self.name_owners(r)?;
                let (message, floor) = (r.whole().into(), Rc::make_mut(&mut self.floor));
                for _ in 0..r.count()? {
                    let (id, furni) = Floor::read(r, &message)?;
                    floor.insert(id, furni);
                }
            }
            Incoming::ObjectAdd => {
                let (id, furni) = Floor::read(r, &r.whole().into())?;
                self.name_owner(furni.owner, r.text()?);
                Rc::make_mut(&mut self.floor).insert(id, furni);
            }
            Incoming::ObjectUpdate => {
                let (id, furni) = Floor::read(r, &r.whole().into())?;
                self.change_floor(id, |before| *before = furni);
            }
            Incoming::ObjectRemove => {
                let id = r.number_in_text()?;
                self.remove_floor(id);
            }
            Incoming::ObjectRemoveMultiple => {
                for _ in 0..r.count()? {
                    let id = r.int()?;
                    self.remove_floor(id);
                }
            }
            Incoming::ObjectDataUpdate => {
                let (id, data) = (r.number_in_text()?, things::stuff(r)?);
                self.change_floor(id, |furni| _ = furni.wear(data));
            }
            Incoming::ObjectsDataUpdate => {
                for _ in 0..r.count()? {
                    let (id, data) = (r.int()?, things::stuff(r)?);
                    self.change_floor(id, |furni| _ = furni.wear(data));
                }
            }
            Incoming::FurniRecolorUpdate => {
                for _ in 0..r.count()? {
                    let ids = (0..r.count()?).map(|_| r.int()).collect::<Option<Vec<_>>>()?;
                    let paint = [r.short()?, r.short()?, r.short()?];
                    ids.into_iter().for_each(|id| self.change_floor(id, |furni| furni.paint = Some(paint)));
                }
            }
            _ => {
                let [id, state] = r.ints()?;
                self.change_floor(id, |furni| _ = furni.wear(&things::plain(state)));
            }
        }
        Some(())
    }

    fn apply_to_wall(&mut self, name: Incoming, r: &mut Reader) -> Option<()> {
        match name {
            Incoming::Items => {
                self.name_owners(r)?;
                for _ in 0..r.count()? {
                    let (id, item) = Wall::read(r)?;
                    Rc::make_mut(&mut self.wall).insert(id, Rc::new(item));
                }
            }
            Incoming::ItemAdd => {
                let (id, item) = Wall::read(r)?;
                self.name_owner(item.owner(), r.text()?);
                Rc::make_mut(&mut self.wall).insert(id, Rc::new(item));
            }
            Incoming::ItemUpdate => {
                let (id, item) = Wall::read(r)?;
                self.change_wall(id, |before| *before = item);
            }
            Incoming::ItemRemove => _ = Rc::make_mut(&mut self.wall).remove(&r.number_in_text()?),
            Incoming::ItemRemoveMultiple => {
                for _ in 0..r.count()? {
                    Rc::make_mut(&mut self.wall).remove(&r.int()?);
                }
            }
            Incoming::ItemStateUpdate => {
                let (id, data) = (r.int()?, r.text()?);
                self.change_wall(id, |item| item.data = data);
            }
            _ => {
                for _ in 0..r.count()? {
                    let (id, data) = (r.int()?, r.text()?);
                    self.change_wall(id, |item| item.data = data);
                }
            }
        }
        Some(())
    }

    fn apply_to_effects(&mut self, name: Incoming, r: &mut Reader) -> Option<()> {
        match name {
            Incoming::FurnitureLabelsAndRegions => {
                self.labels = Shared::default();
                self.read_labels(r)?;
            }
            Incoming::FurnitureLabelsAndRegionsUpdate => {
                self.read_labels(r)?;
                for _ in 0..r.count()? {
                    Rc::make_mut(&mut self.labels).remove(&r.int()?);
                }
            }
            Incoming::WiredFurniTransparency | Incoming::WiredUserTransparency => {
                let some = touched(name, r)?;
                let veil = read_veil(r)?;
                some.into_iter().for_each(|who| wear(&mut self.veils, who, veil));
            }
            Incoming::WiredFurniHighlight | Incoming::WiredUserHighlight => {
                let some = touched(name, r)?;
                let glow = read_glow(r)?;
                some.into_iter().for_each(|who| wear(&mut self.glows, who, glow));
            }
            Incoming::WiredFurniVisualizationState | Incoming::WiredUserVisualizationState => {
                for _ in 0..r.count()? {
                    wear(&mut self.veils, who(name, r.int()?), read_veil(r)?);
                }
                for _ in 0..r.count()? {
                    wear(&mut self.glows, who(name, r.int()?), read_glow(r)?);
                }
            }
            Incoming::VariableFxConfigs => {
                for _ in 0..r.count()? {
                    let start = r.at();
                    let id = r.int()?;
                    r.flag()?;
                    r.ints::<2>()?;
                    r.flag()?;
                    r.ints::<6>()?;
                    r.skip(16)?;
                    pass_extra(r)?;
                    self.gauges.insert(id, r.since(start).into());
                }
            }
            Incoming::VariableFxConfigsRemoved => {
                for _ in 0..r.count()? {
                    self.gauges.remove(&r.int()?);
                }
            }
            Incoming::VariableFxStatus => {
                r.flag()?;
                for _ in 0..r.count()? {
                    let start = r.at();
                    let key = r.text()?;
                    r.flag()?;
                    let kind = if r.flag()? { 'u' } else { 'f' };
                    let id = r.int()?;
                    r.skip(8)?;
                    if r.flag()? {
                        r.skip(16)?;
                    }
                    pass_extra(r)?;
                    self.levels.insert(format!("{key}|{kind}|{id}").into(), r.since(start).into());
                }
            }
            Incoming::VariableFxStatusRemoved => {
                for _ in 0..r.count()? {
                    self.levels.remove(&r.text()?);
                }
            }
            _ => {}
        }
        Some(())
    }

    fn read_labels(&mut self, r: &mut Reader) -> Option<()> {
        for _ in 0..r.count()? {
            let start = r.at();
            let [kind, id] = r.ints()?;
            r.pass_text()?;
            if kind == LABEL {
                r.ints::<2>()?;
                r.flag()?;
            } else {
                r.pass_text()?;
                r.ints::<4>()?;
                r.pass_text()?;
                for _ in 0..r.count()? {
                    r.ints::<4>()?;
                }
            }
            Rc::make_mut(&mut self.labels).insert(id, r.since(start).into());
        }
        Some(())
    }

    fn raise(&mut self, r: &mut Reader) -> Option<()> {
        let width = usize::try_from(Reader::new(&self.heights).int()?).ok()?;
        for _ in 0..r.byte()? {
            let (x, y, height) = (usize::from(r.byte()?), usize::from(r.byte()?), r.short()?);
            let at = 8 + 2 * (y * width + x);
            if let Some(place) = Rc::make_mut(&mut self.heights).get_mut(at..at + 2) {
                place.copy_from_slice(&height.to_be_bytes());
            }
        }
        Some(())
    }

    fn slide(&mut self, r: &mut Reader) -> Option<()> {
        let [_, _, x, y] = r.ints()?;
        for _ in 0..r.count()? {
            let id = r.int()?;
            r.pass_text()?;
            let z = r.text()?;
            self.change_floor(id, |furni| _ = furni.carry(x, y, &z, None));
        }
        r.int()?;
        if r.is_over() || !matches!(r.int()?, 1 | 2) {
            return Some(());
        }
        let index = r.int()?;
        r.pass_text()?;
        let z = r.text()?;
        self.change_unit(index, |unit| unit.status.carry(x, y, z));
        Some(())
    }

    fn follow_wired(&mut self, r: &mut Reader) -> Option<()> {
        for _ in 0..r.count()? {
            let kind = r.int()?;
            match kind {
                0 | 1 => {
                    let [_, _, x, y] = r.ints()?;
                    r.pass_text()?;
                    let z = r.text()?;
                    let id = r.int()?;
                    if kind == 0 {
                        let [_, _, body, head] = r.ints()?;
                        pass_optional(r)?;
                        self.change_unit(id, |unit| {
                            unit.status.carry(x, y, z);
                            (unit.status.body, unit.status.head) = (body, head);
                        });
                    } else {
                        let [_, direction] = r.ints()?;
                        pass_optional(r)?;
                        pass_optional(r)?;
                        self.change_floor(id, |furni| _ = furni.carry(x, y, &z, Some(direction)));
                    }
                }
                2 => {
                    let id = r.int()?;
                    let side = if r.flag()? { 'r' } else { 'l' };
                    let [_, _, _, _, x, y, left, top, _] = r.ints()?;
                    self.change_wall(id, |item| item.location = format!(":w={x},{y} l={left},{top} {side}").into());
                }
                3 => {
                    let [index, body, head] = r.ints()?;
                    self.change_unit(index, |unit| (unit.status.body, unit.status.head) = (body, head));
                }
                _ => {}
            }
        }
        Some(())
    }

    pub fn turned_into(&self, to: &Self) -> Vec<Message> {
        if to.is_empty() {
            return if self.is_empty() { Vec::new() } else { vec![(Incoming::CloseConnection, Vec::new())] };
        }
        let nothing = Self::default();
        let mut out = Vec::new();
        let from = if self.room == to.room {
            self
        } else {
            out.push((Incoming::RoomReady, to.ready.to_vec()));
            &nothing
        };
        from.turn_walls(to, &mut out);
        from.turn_furni(to, &mut out);
        from.turn_units(to, &mut out);
        from.turn_effects(to, &mut out);
        out
    }

    fn turn_walls(&self, to: &Self, out: &mut Vec<Message>) {
        for (_, property) in changed(&self.properties, &to.properties) {
            out.push((Incoming::RoomProperty, property.to_vec()));
        }
        if self.heights != to.heights {
            out.push((Incoming::HeightMap, to.heights.to_vec()));
        }
        if self.plan != to.plan {
            out.push((Incoming::FloorHeightMap, to.plan.to_vec()));
        }
        if self.shape != to.shape && !to.shape.is_empty() {
            out.push((Incoming::RoomVisualizationSettings, to.shape.to_vec()));
        }
        for id in gone(&self.areas, &to.areas) {
            let mut body = self.areas[id].to_vec();
            body[4] = 0;
            out.push((Incoming::AreaHide, body));
        }
        for (_, area) in changed(&self.areas, &to.areas) {
            out.push((Incoming::AreaHide, area.to_vec()));
        }
    }

    fn turn_furni(&self, to: &Self, out: &mut Vec<Message>) {
        if !Rc::ptr_eq(&self.floor, &to.floor) {
            let removed: Vec<i32> = gone(&self.floor, &to.floor).copied().collect();
            remove_many(Incoming::ObjectRemoveMultiple, &removed, out);
            let mut pile = Pile::of(Incoming::Objects, Some(&to.owners));
            let mut painted = Vec::new();
            for (&id, furni) in changed(&self.floor, &to.floor) {
                pile.add(furni.owner, furni.written(), out);
                painted.extend(furni.paint.map(|paint| (id, paint)));
            }
            pile.close(out);
            let mut pile = Pile::of(Incoming::FurniRecolorUpdate, None);
            for (id, [red, green, blue]) in painted {
                let mut w = Writer::default();
                w.int(1).int(id).short(red).short(green).short(blue);
                pile.add(NOBODY, &w.done(), out);
            }
            pile.close(out);
        }
        if !Rc::ptr_eq(&self.wall, &to.wall) {
            let removed: Vec<i32> = gone(&self.wall, &to.wall).copied().collect();
            remove_many(Incoming::ItemRemoveMultiple, &removed, out);
            let mut pile = Pile::of(Incoming::Items, Some(&to.owners));
            for (&id, item) in changed(&self.wall, &to.wall) {
                pile.add(item.owner(), &item.written(id), out);
            }
            pile.close(out);
        }
        if !Rc::ptr_eq(&self.labels, &to.labels) && self.labels != to.labels {
            let new: Vec<&Rc<[u8]>> = changed(&self.labels, &to.labels).map(|(_, label)| label).collect();
            let old: Vec<i32> = gone(&self.labels, &to.labels).copied().collect();
            let mut w = Writer::default();
            w.int(new.len() as i32);
            for label in new {
                w.raw(label);
            }
            w.int(old.len() as i32).ints(&old);
            out.push((Incoming::FurnitureLabelsAndRegionsUpdate, w.done()));
        }
    }

    fn turn_units(&self, to: &Self, out: &mut Vec<Message>) {
        for &index in gone(&self.units, &to.units) {
            out.push((Incoming::UserRemove, leaving(index)));
        }
        let mut arrivals = Pile::of(Incoming::Users, None);
        let mut moves = Pile::of(Incoming::UserUpdate, None);
        let (mut steps, mut marks) = (Vec::new(), Vec::new());
        for (&index, unit) in &to.units {
            let before = self.units.get(&index).filter(|before| before.can_become(unit));
            if before.is_none() {
                if self.units.contains_key(&index) {
                    out.push((Incoming::UserRemove, leaving(index)));
                }
                arrivals.add(NOBODY, &unit.info, out);
            }
            if before.is_none_or(|before| before.status != unit.status) {
                moves.add(NOBODY, &unit.status.written(index), &mut steps);
            }
            for (&name, mark) in &unit.marks {
                if before.and_then(|before| before.marks.get(&name)) != Some(mark) {
                    marks.push((name, mark.to_vec()));
                }
            }
            for &name in before.into_iter().flat_map(|before| gone(&before.marks, &unit.marks)) {
                marks.extend(at_rest(name, index).map(|rest| (name, rest)));
            }
        }
        arrivals.close(out);
        moves.close(&mut steps);
        out.extend(steps);
        out.extend(marks);
    }

    fn is_removed(&self, to: &Self, who: Who) -> bool {
        match who {
            Who::Furni(id) => self.floor.contains_key(&id) && !to.floor.contains_key(&id),
            Who::Unit(index) => {
                self.units.get(&index).is_some_and(|unit| !to.units.get(&index).is_some_and(|now| unit.can_become(now)))
            }
        }
    }

    fn looks_stay<V: PartialEq>(&self, from: &BTreeMap<Who, V>, looks: &BTreeMap<Who, V>, to: &Self) -> bool {
        from.iter().filter(|(who, _)| !self.is_removed(to, **who)).eq(looks.iter())
    }

    fn turn_effects(&self, to: &Self, out: &mut Vec<Message>) {
        if !self.looks_stay(&self.veils, &to.veils, to) || !self.looks_stay(&self.glows, &to.glows, to) {
            for name in [Incoming::WiredFurniVisualizationState, Incoming::WiredUserVisualizationState] {
                self.turn_looks(to, name, out);
            }
        }
        let old: Vec<i32> = gone(&self.gauges, &to.gauges).copied().collect();
        if !old.is_empty() {
            let mut w = Writer::default();
            w.int(old.len() as i32).ints(&old);
            out.push((Incoming::VariableFxConfigsRemoved, w.done()));
        }
        let mut pile = Pile::of(Incoming::VariableFxConfigs, None);
        for (_, gauge) in changed(&self.gauges, &to.gauges) {
            pile.add(NOBODY, gauge, out);
        }
        pile.close(out);
        let mut pile = Pile::of(Incoming::VariableFxStatusRemoved, None);
        for key in gone(&self.levels, &to.levels) {
            let mut w = Writer::default();
            w.text(key);
            pile.add(NOBODY, &w.done(), out);
        }
        pile.close(out);
        let levels: Vec<&Rc<[u8]>> = changed(&self.levels, &to.levels).map(|(_, level)| level).collect();
        for some in levels.chunks(100) {
            let mut w = Writer::default();
            w.flag(true).int(some.len() as i32);
            for level in some {
                w.raw(level);
            }
            out.push((Incoming::VariableFxStatus, w.done()));
        }
    }

    fn turn_looks(&self, to: &Self, name: Incoming, out: &mut Vec<Message>) {
        let of_this = |some: &&Who| who(name, some.id()) == **some;
        let veils: BTreeSet<&Who> = self.veils.keys().chain(to.veils.keys()).filter(of_this).collect();
        let glows: BTreeSet<&Who> = self.glows.keys().chain(to.glows.keys()).filter(of_this).collect();
        if veils.is_empty() && glows.is_empty() {
            return;
        }
        let mut w = Writer::default();
        w.int(veils.len() as i32);
        for who in veils {
            let [veil, lets_click] = to.veils.get(who).copied().unwrap_or_default();
            w.ints(&[who.id(), veil]).flag(lets_click != 0).int(0);
        }
        w.int(glows.len() as i32);
        for who in glows {
            let [kind, strength, color, animation] = to.glows.get(who).copied().unwrap_or_default();
            w.ints(&[who.id(), kind, strength, color, animation, 0]);
        }
        out.push((name, w.done()));
    }
}

fn leaving(index: i32) -> Vec<u8> {
    let mut w = Writer::default();
    w.text(&index.to_string());
    w.done()
}
