//! Changing rooms and exits by hand: moving, weighing, avoiding, naming,
//! linking and removing them.

use super::*;

/// What taking a map in place of the one there was came to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Replaced {
    /// How many rooms the map has now.
    pub rooms: usize,
    /// How many of them it did not have; none if it had no rooms at all.
    pub new: usize,
    /// How many kept the name the user gave them.
    pub renamed: usize,
    /// How many of the rooms the map had added it kept, the map taken not
    /// having them.
    pub added: usize,
    /// How many of the rooms the map had added the map taken had, and were
    /// joined with them.
    pub joined: usize,
}

impl Map {
    /// Takes `rooms` in place of every room there is, all at once and kept
    /// in one go: a map brought from elsewhere, with the room the player
    /// was in, if it is among them.
    ///
    /// What the user set on rooms that are in both, the rooms to avoid,
    /// the names they gave, the exits of their own, and a colour and a
    /// note where the new rooms have none, carries over, and so do the
    /// marks: the same map brought again, newer, keeps them. The rooms the
    /// map added of itself are kept too, or joined with the rooms that are
    /// they (see [`Map::carry_added`]); what is added can no longer be
    /// undone.
    pub fn replace_all(
        &mut self,
        rooms: Vec<Room>,
        current: Option<RoomId>,
    ) -> Result<Replaced, Error> {
        // Their exits in the map's words, which a map brought from
        // elsewhere may keep in the MUD's.
        let mut rooms: HashMap<RoomId, Room> = (rooms.into_iter())
            .map(|mut room| {
                if let Some(exits) = self.respelled(&room.exits) {
                    room.exits = exits;
                }
                (room.id, room)
            })
            .collect();
        let mut replaced = Replaced {
            rooms: rooms.len(),
            ..Replaced::default()
        };
        replaced.new = match self.rooms.is_empty() {
            true => 0,
            false => (rooms.keys())
                .filter(|id| !self.rooms.contains_key(id))
                .count(),
        };
        self.carry_user_settings(&mut rooms, &mut replaced);
        let carried = self.carry_added(&mut rooms);
        let now = |id: RoomId| carried.joined.get(&id).copied().unwrap_or(id);
        replaced.rooms = rooms.len();
        replaced.added = carried.kept;
        replaced.joined = carried.joined.len();
        self.rooms = rooms;
        self.current = current.map(now).filter(|id| self.rooms.contains_key(id));
        self.candidates.clear();
        self.unsaved.clear();
        self.changes.clear();
        self.forget_healing();
        self.revision += 1;
        // In order of number, as the file keeps them, to be written faster.
        let mut ordered: Vec<&Room> = self.rooms.values().collect();
        ordered.sort_unstable_by_key(|room| room.id);
        if let Some(store) = &mut self.store {
            store.replace(ordered)?;
        }
        // The names given to rooms joined name the rooms they were joined
        // with.
        let moved: Vec<(String, RoomId)> = (self.marks.iter())
            .filter(|(_, id)| carried.joined.contains_key(id))
            .map(|(name, id)| (name.clone(), now(*id)))
            .collect();
        for (name, id) in moved {
            self.mark(&name, id)?;
        }
        Ok(replaced)
    }

    /// Carries over to the new rooms what the user set on the ones they
    /// replace, counting the names given.
    fn carry_user_settings(&self, rooms: &mut HashMap<RoomId, Room>, replaced: &mut Replaced) {
        for (id, old) in &self.rooms {
            let Some(room) = rooms.get_mut(id) else {
                continue;
            };
            room.avoid |= old.avoid;
            if old.styled {
                room.colour = old.colour;
                room.shape = old.shape;
                room.symbol.clone_from(&old.symbol);
                room.styled = true;
            } else {
                room.colour = room.colour.or(old.colour);
            }
            if room.note.is_empty() {
                room.note.clone_from(&old.note);
            }
            if old.renamed {
                room.name.clone_from(&old.name);
                room.renamed = true;
                replaced.renamed += 1;
            }
            for (direction, exit) in old.exits.iter().filter(|(_, exit)| exit.custom) {
                room.exits
                    .entry(direction.clone())
                    .or_insert_with(|| exit.clone());
            }
        }
    }

    /// Gives a room a name of the user's in place of the one it has, which
    /// the server reporting the room, or the map taken again, then leaves
    /// as it is. Returns false if there is no such room.
    pub fn rename(&mut self, id: RoomId, name: &str) -> Result<bool, Error> {
        self.edit_room(id, |room| {
            room.name = name.trim().to_owned();
            room.renamed = true;
        })
    }

    /// Moves a room on the map grid. Returns false if there is no such room.
    pub fn move_room(&mut self, id: RoomId, pos: Pos) -> Result<bool, Error> {
        self.edit_room(id, |room| room.pos = pos)
    }

    /// Sets what entering a room costs a route besides the move itself.
    pub fn set_cost(&mut self, id: RoomId, cost: u32) -> Result<bool, Error> {
        self.edit_room(id, |room| room.cost = cost)
    }

    /// Sets the colour a room is drawn in, or gives it back the map's own.
    pub fn set_colour(&mut self, id: RoomId, colour: Option<Colour>) -> Result<bool, Error> {
        self.style(id, |room| room.colour = colour)
    }

    /// Sets the shape a room is drawn in, or gives it back the map's.
    pub fn set_shape(&mut self, id: RoomId, shape: Option<Shape>) -> Result<bool, Error> {
        self.style(id, |room| room.shape = shape)
    }

    /// Sets what is written in a room, a character or two; empty for none.
    pub fn set_symbol(&mut self, id: RoomId, symbol: &str) -> Result<bool, Error> {
        let symbol: String = symbol.trim().chars().take(2).collect();
        self.style(id, |room| room.symbol = symbol)
    }

    /// How the map draws rooms with no colour or shape of their own.
    pub fn appearance(&self) -> Appearance {
        let about = |key: &str| self.about.get(key).map(String::as_str);
        Appearance {
            colour: about(APPEARANCE_COLOUR).and_then(hex_colour),
            shape: about(APPEARANCE_SHAPE)
                .and_then(Shape::from_key)
                .unwrap_or_default(),
        }
    }

    /// Sets how the map draws rooms with no colour or shape of their own.
    pub fn set_appearance(&mut self, appearance: Appearance) -> Result<(), Error> {
        let colour = appearance
            .colour
            .map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"));
        self.set_about(APPEARANCE_COLOUR, colour.as_deref())?;
        let shape = (appearance.shape != Shape::default()).then(|| appearance.shape.key());
        self.set_about(APPEARANCE_SHAPE, shape)?;
        self.revision += 1;
        Ok(())
    }

    /// Changes how a room is drawn, as the user's: kept from then on, unless
    /// it is all the map's own again.
    fn style(&mut self, id: RoomId, change: impl FnOnce(&mut Room)) -> Result<bool, Error> {
        self.edit_room(id, |room| {
            change(room);
            room.styled = room.colour.is_some() || room.shape.is_some() || !room.symbol.is_empty();
        })
    }

    /// Writes a note on a room, or, empty, takes it away.
    pub fn set_note(&mut self, id: RoomId, note: &str) -> Result<bool, Error> {
        self.edit_room(id, |room| room.note = note.trim().to_owned())
    }

    /// Sets whether routes must keep out of a room.
    pub fn set_avoid(&mut self, id: RoomId, avoid: bool) -> Result<bool, Error> {
        self.edit_room(id, |room| room.avoid = avoid)
    }

    /// Adds an exit of the user's own, or changes where an exit leads.
    /// `direction` is what a walk sends to use it unless the exit is given
    /// a command, so it need not be a compass direction.
    pub fn set_exit(&mut self, from: RoomId, direction: &str, to: RoomId) -> Result<bool, Error> {
        let direction = self.direction(direction);
        self.edit_room(from, |room| {
            let exit = room.exits.entry(direction).or_insert(Exit {
                custom: true,
                ..Exit::default()
            });
            exit.to = to;
        })
    }

    /// Changes an exit's cost, lock or command. Returns false if there is
    /// no such room or exit.
    pub fn edit_exit(
        &mut self,
        from: RoomId,
        direction: &str,
        edit: impl FnOnce(&mut Exit),
    ) -> Result<bool, Error> {
        let direction = self.direction(direction);
        let has_exit =
            (self.rooms.get(&from)).is_some_and(|room| room.exits.contains_key(&direction));
        if !has_exit {
            return Ok(false);
        }
        self.edit_room(from, |room| {
            room.exits.entry(direction).and_modify(edit);
        })
    }

    /// Takes away the exit of `from` going `direction`: whether there was
    /// one.
    pub fn remove_exit(&mut self, from: RoomId, direction: &str) -> Result<bool, Error> {
        let direction = self.direction(direction);
        let mut had = false;
        let found = self.edit_room(from, |room| had = room.exits.remove(&direction).is_some())?;
        Ok(found && had)
    }

    pub(super) fn edit_room(
        &mut self,
        id: RoomId,
        edit: impl FnOnce(&mut Room),
    ) -> Result<bool, Error> {
        let Some(mut room) = self.rooms.get(&id).cloned() else {
            return Ok(false);
        };
        edit(&mut room);
        self.keep([id]);
        self.rooms.insert(id, room);
        Ok(true)
    }

    /// Forgets a room. Exits of other rooms that led to it remain, as
    /// exits to an unexplored room. Returns false if there is no such room.
    pub fn remove_room(&mut self, id: RoomId) -> Result<bool, Error> {
        if self.rooms.remove(&id).is_none() {
            return Ok(false);
        }
        // Its marks go with it: there is nowhere for them to lead.
        let marks: Vec<String> = (self.marks.iter())
            .filter(|(_, room)| **room == id)
            .map(|(mark, _)| mark.clone())
            .collect();
        for mark in marks {
            self.unmark(&mark)?;
        }
        if self.current == Some(id) {
            self.current = None;
        }
        self.unsaved.remove(&id);
        self.revision += 1;
        match &mut self.store {
            Some(store) => store.delete(id).map(|()| true),
            None => Ok(true),
        }
    }
}

/// Where the map keeps how it draws rooms of no look of their own.
const APPEARANCE_COLOUR: &str = "appearance colour";
const APPEARANCE_SHAPE: &str = "appearance shape";

/// A colour written `#rrggbb`.
fn hex_colour(text: &str) -> Option<Colour> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([red, green, blue])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colour_requires_six_hex_digits() {
        assert_eq!(hex_colour("#1a2B3c"), Some([0x1a, 0x2b, 0x3c]));
        assert_eq!(hex_colour("#fff"), None);
        assert_eq!(hex_colour("#12345"), None);
        assert_eq!(hex_colour("#1234567"), None);
        assert_eq!(hex_colour("#+12345"), None);
        assert_eq!(hex_colour("123456"), None);
        assert_eq!(hex_colour("#gggggg"), None);
    }

    #[test]
    fn pos_math_does_not_overflow() {
        let min = Pos {
            x: i32::MIN,
            y: 0,
            z: 0,
        };
        let max = Pos {
            x: i32::MAX,
            y: 0,
            z: 0,
        };
        assert_eq!(min.steps_to(max, (1, 0, 0)), None);
        assert_eq!(Pos::default().steps_to(min, (-1, 0, 0)), None);
        assert_eq!(max.offset((10, 0, 0), 1), max);
        assert_eq!(min.offset((10, 0, 0), -1), min);
    }
}
