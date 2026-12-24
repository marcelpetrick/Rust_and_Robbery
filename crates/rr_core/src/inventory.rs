// SPDX-License-Identifier: GPL-3.0-or-later
//! Items, stack limits and numbered equipment slots.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Most arrows of one kind the quiver holds.
pub const ARROW_STACK_LIMIT: u32 = 20;
/// Most portions of one food kind the satchel holds.
pub const FOOD_STACK_LIMIT: u32 = 5;
/// Most pieces of meat the satchel holds.
pub const MEAT_STACK_LIMIT: u32 = 3;
/// Loot at or above this value gets the "very valuable" description.
pub const PRECIOUS_LOOT_VALUE: u32 = 100;

/// Arrow heads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArrowKind {
    /// Ordinary pointy arrow. Lethal.
    Broadhead,
    /// Puts out flames.
    Water,
    /// Sets designated combustible things alight.
    Fire,
    /// Knocks people about without making holes.
    Blunt,
    /// Delayed, fictional, unpleasant.
    Poison,
}

impl ArrowKind {
    /// Every arrow kind in quiver order.
    pub const ALL: [Self; 5] = [
        Self::Broadhead,
        Self::Water,
        Self::Fire,
        Self::Blunt,
        Self::Poison,
    ];

    /// Position in [`ArrowKind::ALL`].
    pub fn index(self) -> usize {
        match self {
            Self::Broadhead => 0,
            Self::Water => 1,
            Self::Fire => 2,
            Self::Blunt => 3,
            Self::Poison => 4,
        }
    }

    /// The number key that chooses this kind by default: the arrows follow
    /// the three equipment slots, 4 to 8 in quiver order.
    pub fn slot_number(self) -> u8 {
        match self {
            Self::Broadhead => 4,
            Self::Water => 5,
            Self::Fire => 6,
            Self::Blunt => 7,
            Self::Poison => 8,
        }
    }

    /// The kind as a lower-case word for running text.
    pub fn word(self) -> &'static str {
        match self {
            Self::Broadhead => "broadhead",
            Self::Water => "water",
            Self::Fire => "fire",
            Self::Blunt => "blunt",
            Self::Poison => "poison",
        }
    }
}

/// Things to eat. Food heals a little and nothing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FoodKind {
    /// Small and crunchy.
    Apple,
    /// A heel of bread.
    Bread,
    /// A wedge of cheese.
    Cheese,
    /// Half a roast chicken. Someone's dinner, now yours.
    RoastChicken,
}

impl FoodKind {
    /// Every food kind.
    pub const ALL: [Self; 4] = [Self::Apple, Self::Bread, Self::Cheese, Self::RoastChicken];

    /// Position in [`FoodKind::ALL`].
    pub fn index(self) -> usize {
        match self {
            Self::Apple => 0,
            Self::Bread => 1,
            Self::Cheese => 2,
            Self::RoastChicken => 3,
        }
    }

    /// Most hit points one portion can restore.
    pub fn heal_amount(self) -> f32 {
        match self {
            Self::Apple => 5.0,
            Self::Bread => 10.0,
            Self::Cheese => 12.0,
            Self::RoastChicken => 18.0,
        }
    }
}

/// Identifier of a key, for example `"cellar"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyId(pub String);

/// One piece of carried loot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootItem {
    /// Display name.
    pub name: String,
    /// Value in coins.
    pub value: u32,
}

/// Anything the player can carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    /// The bow (slot 3).
    Bow,
    /// The blackjack (slot 1).
    Blackjack,
    /// The sword (slot 2).
    Sword,
    /// One arrow.
    Arrow(ArrowKind),
    /// One portion of food.
    Food(FoodKind),
    /// Valuables.
    Loot {
        /// Display name.
        name: String,
        /// Value in coins.
        value: u32,
    },
    /// A key.
    Key(KeyId),
    /// A mission item, identified by name.
    QuestItem(String),
    /// A piece of meat, for a dog rather than for the thief.
    Meat,
}

/// Equipment that can be held in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Equip {
    /// Slot 1.
    Blackjack,
    /// Slot 2.
    Sword,
    /// Slot 3.
    Bow,
}

impl Equip {
    /// The number key that selects this equipment.
    pub fn slot_number(self) -> u8 {
        match self {
            Self::Blackjack => 1,
            Self::Sword => 2,
            Self::Bow => 3,
        }
    }
}

/// Why an inventory change was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InventoryError {
    /// The stack is at its limit.
    StackFull {
        /// The item that did not fit.
        item: ItemKind,
        /// The stack limit.
        limit: u32,
    },
    /// Unique item already carried.
    AlreadyOwned(ItemKind),
    /// The item is not in the inventory.
    NotCarried(ItemKind),
    /// No equipment is bound to this number.
    InvalidSlot(u8),
    /// The slot exists but its equipment is not carried.
    NotOwned(Equip),
    /// No arrows of this kind are left in the quiver.
    NoArrows(ArrowKind),
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StackFull { limit, .. } => write!(f, "you cannot carry more than {limit}"),
            Self::AlreadyOwned(_) => write!(f, "you already have one"),
            Self::NotCarried(_) => write!(f, "you are not carrying that"),
            Self::InvalidSlot(n) => write!(f, "nothing is bound to slot {n}"),
            Self::NotOwned(e) => write!(f, "you do not own the {e:?} yet"),
            Self::NoArrows(k) => write!(f, "no {} arrows left in the quiver", k.word()),
        }
    }
}

impl std::error::Error for InventoryError {}

/// Everything the player carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    /// Carries the bow.
    pub bow: bool,
    /// Carries the blackjack.
    pub blackjack: bool,
    /// Carries the sword.
    pub sword: bool,
    /// Arrow counts, indexed by [`ArrowKind::index`].
    pub arrows: [u32; 5],
    /// Food counts, indexed by [`FoodKind::index`].
    pub food: [u32; 4],
    /// Carried valuables.
    pub loot: Vec<LootItem>,
    /// Carried keys.
    pub keys: Vec<KeyId>,
    /// Carried mission items.
    pub quest_items: Vec<String>,
    /// Pieces of meat for dogs. Missing in saves from before animals.
    #[serde(default)]
    pub meat: u32,
    /// Equipment in hand.
    pub selected: Option<Equip>,
    /// Arrow kind that will be nocked next.
    pub arrow_kind: ArrowKind,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            bow: false,
            blackjack: false,
            sword: false,
            arrows: [0; 5],
            food: [0; 4],
            loot: Vec::new(),
            keys: Vec::new(),
            quest_items: Vec::new(),
            meat: 0,
            selected: None,
            arrow_kind: ArrowKind::Broadhead,
        }
    }
}

/// The equipment bound to a number key: 1 = blackjack, 2 = sword, 3 = bow.
pub fn slot(n: u8) -> Option<Equip> {
    match n {
        1 => Some(Equip::Blackjack),
        2 => Some(Equip::Sword),
        3 => Some(Equip::Bow),
        _ => None,
    }
}

impl Inventory {
    /// Empty inventory.
    pub fn new() -> Self {
        Self::default()
    }

    /// The equipment on number key `n`, if it is carried.
    /// See the free function [`slot`] for the fixed key mapping.
    pub fn slot(&self, n: u8) -> Option<Equip> {
        slot(n).filter(|e| self.owns(*e))
    }

    /// Whether the equipment is carried.
    pub fn owns(&self, equip: Equip) -> bool {
        match equip {
            Equip::Blackjack => self.blackjack,
            Equip::Sword => self.sword,
            Equip::Bow => self.bow,
        }
    }

    /// Empties the hand when a damaged save file put equipment in it that
    /// is not carried.
    pub(crate) fn repair(&mut self) {
        self.selected = self.selected.filter(|e| self.owns(*e));
    }

    fn equip_flag(&mut self, equip: Equip) -> &mut bool {
        match equip {
            Equip::Blackjack => &mut self.blackjack,
            Equip::Sword => &mut self.sword,
            Equip::Bow => &mut self.bow,
        }
    }

    /// Adds one item.
    ///
    /// # Errors
    /// [`InventoryError::StackFull`] when a stack limit is reached and
    /// [`InventoryError::AlreadyOwned`] for a second copy of a unique item.
    pub fn add(&mut self, item: ItemKind) -> Result<(), InventoryError> {
        match &item {
            ItemKind::Bow => self.add_equip(Equip::Bow, item),
            ItemKind::Blackjack => self.add_equip(Equip::Blackjack, item),
            ItemKind::Sword => self.add_equip(Equip::Sword, item),
            ItemKind::Arrow(k) => add_stack(&mut self.arrows[k.index()], ARROW_STACK_LIMIT, item),
            ItemKind::Food(k) => add_stack(&mut self.food[k.index()], FOOD_STACK_LIMIT, item),
            ItemKind::Loot { name, value } => {
                self.loot.push(LootItem {
                    name: name.clone(),
                    value: *value,
                });
                Ok(())
            }
            ItemKind::Key(id) => add_unique(&mut self.keys, id.clone(), item),
            ItemKind::QuestItem(name) => add_unique(&mut self.quest_items, name.clone(), item),
            ItemKind::Meat => add_stack(&mut self.meat, MEAT_STACK_LIMIT, item),
        }
    }

    fn add_equip(&mut self, equip: Equip, item: ItemKind) -> Result<(), InventoryError> {
        let flag = self.equip_flag(equip);
        if *flag {
            return Err(InventoryError::AlreadyOwned(item));
        }
        *flag = true;
        Ok(())
    }

    /// Adds up to `n` arrows and returns how many fit.
    pub fn add_arrows(&mut self, kind: ArrowKind, n: u32) -> u32 {
        let count = &mut self.arrows[kind.index()];
        let added = n.min(ARROW_STACK_LIMIT.saturating_sub(*count));
        *count += added;
        added
    }

    /// Removes one item.
    ///
    /// Removing equipment that is in hand also empties the hand.
    ///
    /// # Errors
    /// [`InventoryError::NotCarried`] when the item is not there.
    pub fn remove(&mut self, item: &ItemKind) -> Result<(), InventoryError> {
        let removed = match item {
            ItemKind::Bow => self.remove_equip(Equip::Bow),
            ItemKind::Blackjack => self.remove_equip(Equip::Blackjack),
            ItemKind::Sword => self.remove_equip(Equip::Sword),
            ItemKind::Arrow(k) => remove_stack(&mut self.arrows[k.index()]),
            ItemKind::Food(k) => remove_stack(&mut self.food[k.index()]),
            ItemKind::Loot { name, value } => {
                remove_first(&mut self.loot, |l| l.name == *name && l.value == *value)
            }
            ItemKind::Key(id) => remove_first(&mut self.keys, |k| k == id),
            ItemKind::QuestItem(name) => remove_first(&mut self.quest_items, |q| q == name),
            ItemKind::Meat => remove_stack(&mut self.meat),
        };
        if removed {
            Ok(())
        } else {
            Err(InventoryError::NotCarried(item.clone()))
        }
    }

    fn remove_equip(&mut self, equip: Equip) -> bool {
        let flag = self.equip_flag(equip);
        let had = *flag;
        *flag = false;
        if self.selected == Some(equip) {
            self.selected = None;
        }
        had
    }

    /// How many of this item are carried (0 or 1 for unique items).
    pub fn count(&self, item: &ItemKind) -> u32 {
        match item {
            ItemKind::Bow => u32::from(self.bow),
            ItemKind::Blackjack => u32::from(self.blackjack),
            ItemKind::Sword => u32::from(self.sword),
            ItemKind::Arrow(k) => self.arrows[k.index()],
            ItemKind::Food(k) => self.food[k.index()],
            ItemKind::Loot { name, value } => self
                .loot
                .iter()
                .filter(|l| l.name == *name && l.value == *value)
                .count() as u32,
            ItemKind::Key(id) => u32::from(self.keys.contains(id)),
            ItemKind::QuestItem(name) => u32::from(self.quest_items.contains(name)),
            ItemKind::Meat => self.meat,
        }
    }

    /// Whether a key is carried.
    pub fn has_key(&self, id: &KeyId) -> bool {
        self.keys.contains(id)
    }

    /// Total value of carried loot.
    /// Saturates at `u32::MAX` instead of overflowing.
    pub fn loot_total(&self) -> u32 {
        self.loot
            .iter()
            .fold(0, |total, l| total.saturating_add(l.value))
    }

    /// Takes the equipment bound to number `n` in hand.
    ///
    /// # Errors
    /// [`InventoryError::InvalidSlot`] for an unbound number and
    /// [`InventoryError::NotOwned`] when the equipment is not carried yet.
    pub fn select(&mut self, n: u8) -> Result<Equip, InventoryError> {
        let equip = slot(n).ok_or(InventoryError::InvalidSlot(n))?;
        if !self.owns(equip) {
            return Err(InventoryError::NotOwned(equip));
        }
        self.selected = Some(equip);
        Ok(equip)
    }

    /// Switches to the next arrow kind that has arrows left, wrapping around.
    /// Returns the new kind, or `None` (no change) when the quiver is empty.
    pub fn cycle_arrow(&mut self) -> Option<ArrowKind> {
        let start = self.arrow_kind.index();
        let next = (1..=ArrowKind::ALL.len())
            .map(|step| ArrowKind::ALL[(start + step) % ArrowKind::ALL.len()])
            .find(|k| self.arrows[k.index()] > 0)?;
        self.arrow_kind = next;
        Some(next)
    }

    /// Chooses the arrow kind to nock and takes the bow in hand if it is
    /// carried. Without a bow only the choice is kept for later.
    ///
    /// # Errors
    /// [`InventoryError::NoArrows`] when none of that kind are left; then
    /// nothing changes.
    pub fn select_arrow(&mut self, kind: ArrowKind) -> Result<ArrowKind, InventoryError> {
        if self.arrows[kind.index()] == 0 {
            return Err(InventoryError::NoArrows(kind));
        }
        self.arrow_kind = kind;
        if self.bow {
            self.selected = Some(Equip::Bow);
        }
        Ok(kind)
    }

    /// The arrow on the string: the bow is in hand and an arrow of the
    /// chosen kind is left.
    pub fn nocked_arrow(&self) -> Option<ArrowKind> {
        (self.selected == Some(Equip::Bow) && self.arrows[self.arrow_kind.index()] > 0)
            .then_some(self.arrow_kind)
    }

    /// Removes one arrow of the selected kind for firing.
    /// Returns `None` when none of that kind are left.
    pub fn take_arrow(&mut self) -> Option<ArrowKind> {
        let kind = self.arrow_kind;
        remove_stack(&mut self.arrows[kind.index()]).then_some(kind)
    }
}

fn add_stack(count: &mut u32, limit: u32, item: ItemKind) -> Result<(), InventoryError> {
    if *count >= limit {
        return Err(InventoryError::StackFull { item, limit });
    }
    *count += 1;
    Ok(())
}

fn remove_stack(count: &mut u32) -> bool {
    if *count == 0 {
        return false;
    }
    *count -= 1;
    true
}

fn add_unique<T: PartialEq>(
    list: &mut Vec<T>,
    value: T,
    item: ItemKind,
) -> Result<(), InventoryError> {
    if list.contains(&value) {
        return Err(InventoryError::AlreadyOwned(item));
    }
    list.push(value);
    Ok(())
}

fn remove_first<T>(list: &mut Vec<T>, pred: impl Fn(&T) -> bool) -> bool {
    list.iter().position(pred).map(|i| list.remove(i)).is_some()
}

/// Flavour text for an item.
pub fn description(item: &ItemKind) -> &'static str {
    match item {
        ItemKind::Bow => "A yew bow. Points arrows at problems. Occasionally at the right ones.",
        ItemKind::Blackjack => {
            "A leather sap full of sand. For people who need a nap and don't know it yet."
        }
        ItemKind::Sword => "A sword. Fine for duels, terrible for a career in quiet burglary.",
        ItemKind::Arrow(kind) => arrow_description(*kind),
        ItemKind::Food(kind) => food_description(*kind),
        ItemKind::Loot { value, .. } => {
            if *value >= PRECIOUS_LOOT_VALUE {
                "Worth more than your boots, your house and, frankly, you."
            } else {
                "Shiny. Portable. Formerly someone else's."
            }
        }
        ItemKind::Key(_) => "Opens a door. Which door? That's the fun part.",
        ItemKind::QuestItem(_) => "Important. Do not sell, lose, or eat.",
        ItemKind::Meat => {
            "A lump of meat. Not for you. For the dog, who will love you for exactly six seconds."
        }
    }
}

fn arrow_description(kind: ArrowKind) -> &'static str {
    match kind {
        ArrowKind::Broadhead => "A broadhead arrow. Solves problems permanently. Mind the mess.",
        ArrowKind::Water => "Water arrow. Puts out torches, candles and the ambitions of fire.",
        ArrowKind::Fire => "Fire arrow. A torch with delusions of flight. Handle with regret.",
        ArrowKind::Blunt => "Blunt arrow. Says 'excuse me' at ninety paces. Very firmly.",
        ArrowKind::Poison => "Poison arrow. Slow, unkind and frowned upon by everyone.",
    }
}

fn food_description(kind: FoodKind) -> &'static str {
    match kind {
        FoodKind::Apple => "An apple. Keeps the physician away, but not the guards.",
        FoodKind::Bread => "Day-old bread. Possibly week-old. Still technically food.",
        FoodKind::Cheese => "A wedge of cheese. Smells like a cellar. Tastes like victory.",
        FoodKind::RoastChicken => "Half a roast chicken. The other half was evidence.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loot(name: &str, value: u32) -> ItemKind {
        ItemKind::Loot {
            name: name.to_owned(),
            value,
        }
    }

    #[test]
    fn arrow_keys_follow_the_equipment_slots_in_quiver_order() {
        let keys: Vec<u8> = ArrowKind::ALL.iter().map(|k| k.slot_number()).collect();
        assert_eq!(keys, vec![4, 5, 6, 7, 8]);
        let words: Vec<&str> = ArrowKind::ALL.iter().map(|k| k.word()).collect();
        assert_eq!(words, vec!["broadhead", "water", "fire", "blunt", "poison"]);
        for e in [Equip::Blackjack, Equip::Sword, Equip::Bow] {
            assert!(e.slot_number() < ArrowKind::Broadhead.slot_number());
        }
    }

    #[test]
    fn choosing_an_arrow_puts_it_on_the_bow() {
        let mut inv = Inventory::new();
        inv.bow = true;
        inv.sword = true;
        inv.selected = Some(Equip::Sword);
        inv.add_arrows(ArrowKind::Fire, 2);
        assert_eq!(inv.select_arrow(ArrowKind::Fire), Ok(ArrowKind::Fire));
        assert_eq!(inv.arrow_kind, ArrowKind::Fire);
        assert_eq!(inv.selected, Some(Equip::Bow), "the bow comes to hand");
        assert_eq!(inv.arrows[ArrowKind::Fire.index()], 2, "nothing is used up");
    }

    #[test]
    fn an_empty_arrow_kind_cannot_be_chosen() {
        let mut inv = Inventory::new();
        inv.bow = true;
        inv.selected = Some(Equip::Bow);
        inv.add_arrows(ArrowKind::Broadhead, 1);
        assert_eq!(
            inv.select_arrow(ArrowKind::Water),
            Err(InventoryError::NoArrows(ArrowKind::Water))
        );
        assert_eq!(inv.arrow_kind, ArrowKind::Broadhead, "unchanged");
        assert_eq!(inv.selected, Some(Equip::Bow));
    }

    #[test]
    fn arrows_without_a_bow_are_chosen_but_stay_in_the_quiver() {
        let mut inv = Inventory::new();
        inv.blackjack = true;
        inv.selected = Some(Equip::Blackjack);
        inv.add_arrows(ArrowKind::Blunt, 3);
        assert_eq!(inv.select_arrow(ArrowKind::Blunt), Ok(ArrowKind::Blunt));
        assert_eq!(inv.arrow_kind, ArrowKind::Blunt);
        assert_eq!(inv.selected, Some(Equip::Blackjack), "no bow to take up");
        assert_eq!(inv.nocked_arrow(), None);
    }

    #[test]
    fn only_the_bow_in_hand_with_an_arrow_left_has_one_nocked() {
        let mut inv = Inventory::new();
        assert_eq!(inv.nocked_arrow(), None);
        inv.bow = true;
        inv.add_arrows(ArrowKind::Fire, 1);
        inv.arrow_kind = ArrowKind::Fire;
        assert_eq!(inv.nocked_arrow(), None, "the bow is not in hand");
        inv.selected = Some(Equip::Bow);
        assert_eq!(inv.nocked_arrow(), Some(ArrowKind::Fire));
        assert_eq!(inv.take_arrow(), Some(ArrowKind::Fire));
        assert_eq!(inv.nocked_arrow(), None, "the quiver slot is empty");
    }

    #[test]
    fn indices_match_all_order() {
        for (i, k) in ArrowKind::ALL.iter().enumerate() {
            assert_eq!(k.index(), i);
        }
        for (i, k) in FoodKind::ALL.iter().enumerate() {
            assert_eq!(k.index(), i);
        }
    }

    #[test]
    fn food_heal_amounts() {
        let amounts: Vec<f32> = FoodKind::ALL.iter().map(|f| f.heal_amount()).collect();
        assert_eq!(amounts, vec![5.0, 10.0, 12.0, 18.0]);
    }

    #[test]
    fn slots_map_numbers_to_equipment() {
        assert_eq!(slot(0), None);
        assert_eq!(slot(1), Some(Equip::Blackjack));
        assert_eq!(slot(2), Some(Equip::Sword));
        assert_eq!(slot(3), Some(Equip::Bow));
        assert_eq!(slot(4), None);
        for e in [Equip::Blackjack, Equip::Sword, Equip::Bow] {
            assert_eq!(slot(e.slot_number()), Some(e));
        }
    }

    #[test]
    fn equipment_is_unique() {
        let mut inv = Inventory::new();
        for item in [ItemKind::Bow, ItemKind::Blackjack, ItemKind::Sword] {
            assert_eq!(inv.count(&item), 0);
            assert_eq!(inv.add(item.clone()), Ok(()));
            assert_eq!(inv.count(&item), 1);
            assert_eq!(
                inv.add(item.clone()),
                Err(InventoryError::AlreadyOwned(item))
            );
        }
        assert_eq!((inv.bow, inv.blackjack, inv.sword), (true, true, true));
    }

    #[test]
    fn select_requires_owned_and_valid_slot() {
        let mut inv = Inventory::new();
        assert_eq!(inv.select(3), Err(InventoryError::NotOwned(Equip::Bow)));
        assert_eq!(inv.select(9), Err(InventoryError::InvalidSlot(9)));
        assert_eq!(inv.selected, None);
        inv.add(ItemKind::Bow).unwrap();
        assert_eq!(inv.select(3), Ok(Equip::Bow));
        assert_eq!(inv.selected, Some(Equip::Bow));
        inv.add(ItemKind::Blackjack).unwrap();
        inv.add(ItemKind::Sword).unwrap();
        assert_eq!(inv.select(1), Ok(Equip::Blackjack));
        assert_eq!(inv.select(2), Ok(Equip::Sword));
        assert_eq!(inv.selected, Some(Equip::Sword));
    }

    #[test]
    fn removing_selected_equipment_empties_hand() {
        let mut inv = Inventory::new();
        inv.add(ItemKind::Bow).unwrap();
        inv.add(ItemKind::Sword).unwrap();
        inv.select(3).unwrap();
        assert_eq!(inv.remove(&ItemKind::Sword), Ok(()));
        assert_eq!(inv.selected, Some(Equip::Bow));
        assert_eq!(inv.remove(&ItemKind::Bow), Ok(()));
        assert_eq!(inv.selected, None);
        assert_eq!(
            inv.remove(&ItemKind::Bow),
            Err(InventoryError::NotCarried(ItemKind::Bow))
        );
        assert_eq!(
            inv.remove(&ItemKind::Blackjack),
            Err(InventoryError::NotCarried(ItemKind::Blackjack))
        );
    }

    #[test]
    fn arrow_stack_limit_is_enforced() {
        let mut inv = Inventory::new();
        let item = ItemKind::Arrow(ArrowKind::Water);
        for _ in 0..ARROW_STACK_LIMIT {
            inv.add(item.clone()).unwrap();
        }
        assert_eq!(inv.count(&item), 20);
        assert_eq!(
            inv.add(item.clone()),
            Err(InventoryError::StackFull {
                item: item.clone(),
                limit: 20
            })
        );
        assert_eq!(inv.count(&item), 20);
        assert_eq!(inv.count(&ItemKind::Arrow(ArrowKind::Fire)), 0);
    }

    #[test]
    fn inventory_slot_shows_only_carried_equipment() {
        let mut inv = Inventory::new();
        assert_eq!(inv.slot(3), None);
        inv.add(ItemKind::Bow).unwrap();
        assert_eq!(inv.slot(3), Some(Equip::Bow));
        assert_eq!(inv.slot(1), None);
        assert_eq!(inv.slot(7), None);
    }

    #[test]
    fn corrupt_counts_do_not_overflow() {
        let mut inv = Inventory::new();
        inv.arrows[0] = 25;
        assert_eq!(inv.add_arrows(ArrowKind::Broadhead, 3), 0);
        assert_eq!(inv.arrows[0], 25);
        inv.add(loot("crown", u32::MAX - 1)).unwrap();
        inv.add(loot("cup", 5)).unwrap();
        assert_eq!(inv.loot_total(), u32::MAX);
    }

    #[test]
    fn remove_arrow_until_empty() {
        let mut inv = Inventory::new();
        let item = ItemKind::Arrow(ArrowKind::Blunt);
        inv.add(item.clone()).unwrap();
        assert_eq!(inv.remove(&item), Ok(()));
        assert_eq!(inv.count(&item), 0);
        assert_eq!(
            inv.remove(&item),
            Err(InventoryError::NotCarried(item.clone()))
        );
    }

    #[test]
    fn add_arrows_fills_up_to_limit() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_arrows(ArrowKind::Broadhead, 12), 12);
        assert_eq!(inv.add_arrows(ArrowKind::Broadhead, 12), 8);
        assert_eq!(inv.add_arrows(ArrowKind::Broadhead, 1), 0);
        assert_eq!(inv.arrows[0], 20);
    }

    #[test]
    fn food_stack_limit_and_removal() {
        let mut inv = Inventory::new();
        let item = ItemKind::Food(FoodKind::Cheese);
        for _ in 0..FOOD_STACK_LIMIT {
            inv.add(item.clone()).unwrap();
        }
        assert_eq!(
            inv.add(item.clone()),
            Err(InventoryError::StackFull {
                item: item.clone(),
                limit: 5
            })
        );
        assert_eq!(inv.remove(&item), Ok(()));
        assert_eq!(inv.count(&item), 4);
        let apple = ItemKind::Food(FoodKind::Apple);
        assert_eq!(inv.remove(&apple), Err(InventoryError::NotCarried(apple)));
    }

    #[test]
    fn loot_totals_update() {
        let mut inv = Inventory::new();
        assert_eq!(inv.loot_total(), 0);
        inv.add(loot("Silver goblet", 75)).unwrap();
        inv.add(loot("Silver goblet", 75)).unwrap();
        inv.add(loot("Gold ring 💍", 120)).unwrap();
        assert_eq!(inv.loot_total(), 270);
        assert_eq!(inv.count(&loot("Silver goblet", 75)), 2);
        assert_eq!(inv.count(&loot("Silver goblet", 74)), 0);
        assert_eq!(inv.remove(&loot("Silver goblet", 75)), Ok(()));
        assert_eq!(inv.loot_total(), 195);
        assert_eq!(
            inv.remove(&loot("Silver goblet", 999)),
            Err(InventoryError::NotCarried(loot("Silver goblet", 999)))
        );
        assert_eq!(inv.loot[0].name, "Silver goblet");
        assert_eq!(inv.loot[1].name, "Gold ring 💍");
    }

    #[test]
    fn keys_and_quest_items_are_unique() {
        let mut inv = Inventory::new();
        let key = ItemKind::Key(KeyId("Kellertür".to_owned()));
        assert_eq!(inv.add(key.clone()), Ok(()));
        assert_eq!(
            inv.add(key.clone()),
            Err(InventoryError::AlreadyOwned(key.clone()))
        );
        assert!(inv.has_key(&KeyId("Kellertür".to_owned())));
        assert!(!inv.has_key(&KeyId("attic".to_owned())));
        assert_eq!(inv.count(&key), 1);
        assert_eq!(inv.remove(&key), Ok(()));
        assert_eq!(inv.count(&key), 0);
        assert_eq!(inv.remove(&key), Err(InventoryError::NotCarried(key)));

        let quest = ItemKind::QuestItem("Ledger of Lord Ömer".to_owned());
        assert_eq!(inv.add(quest.clone()), Ok(()));
        assert_eq!(
            inv.add(quest.clone()),
            Err(InventoryError::AlreadyOwned(quest.clone()))
        );
        assert_eq!(inv.count(&quest), 1);
        assert_eq!(inv.remove(&quest), Ok(()));
        assert_eq!(inv.count(&quest), 0);
        assert_eq!(inv.remove(&quest), Err(InventoryError::NotCarried(quest)));
    }

    #[test]
    fn cycle_arrow_skips_empty_kinds_and_wraps() {
        let mut inv = Inventory::new();
        assert_eq!(inv.cycle_arrow(), None);
        assert_eq!(inv.arrow_kind, ArrowKind::Broadhead);
        inv.add_arrows(ArrowKind::Fire, 1);
        inv.add_arrows(ArrowKind::Broadhead, 2);
        assert_eq!(inv.cycle_arrow(), Some(ArrowKind::Fire));
        assert_eq!(inv.cycle_arrow(), Some(ArrowKind::Broadhead));
        assert_eq!(inv.cycle_arrow(), Some(ArrowKind::Fire));
        inv.add_arrows(ArrowKind::Poison, 1);
        assert_eq!(inv.cycle_arrow(), Some(ArrowKind::Poison));
        assert_eq!(inv.cycle_arrow(), Some(ArrowKind::Broadhead));
    }

    #[test]
    fn cycle_arrow_stays_when_only_current_kind_left() {
        let mut inv = Inventory::new();
        inv.add_arrows(ArrowKind::Broadhead, 3);
        assert_eq!(inv.cycle_arrow(), Some(ArrowKind::Broadhead));
    }

    #[test]
    fn take_arrow_consumes_selected_kind() {
        let mut inv = Inventory::new();
        inv.add_arrows(ArrowKind::Broadhead, 1);
        assert_eq!(inv.take_arrow(), Some(ArrowKind::Broadhead));
        assert_eq!(inv.take_arrow(), None);
        assert_eq!(inv.arrows[0], 0);
    }

    #[test]
    fn descriptions_exist_for_everything() {
        let mut items = vec![
            ItemKind::Bow,
            ItemKind::Blackjack,
            ItemKind::Sword,
            ItemKind::Key(KeyId("k".to_owned())),
            ItemKind::QuestItem("q".to_owned()),
            ItemKind::Meat,
            loot("cup", 5),
            loot("crown", 500),
        ];
        items.extend(ArrowKind::ALL.iter().map(|k| ItemKind::Arrow(*k)));
        items.extend(FoodKind::ALL.iter().map(|k| ItemKind::Food(*k)));
        let texts: Vec<&str> = items.iter().map(description).collect();
        for t in &texts {
            assert!(t.chars().count() > 20, "{t}");
        }
        let mut unique = texts.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), texts.len());
    }

    #[test]
    fn loot_description_threshold() {
        let cheap = description(&loot("spoon", 99));
        let dear = description(&loot("spoon", 100));
        assert_eq!(cheap, "Shiny. Portable. Formerly someone else's.");
        assert_eq!(
            dear,
            "Worth more than your boots, your house and, frankly, you."
        );
    }

    #[test]
    fn error_messages() {
        let full = InventoryError::StackFull {
            item: ItemKind::Arrow(ArrowKind::Blunt),
            limit: 20,
        };
        assert_eq!(full.to_string(), "you cannot carry more than 20");
        assert_eq!(
            InventoryError::AlreadyOwned(ItemKind::Bow).to_string(),
            "you already have one"
        );
        assert_eq!(
            InventoryError::NotCarried(ItemKind::Bow).to_string(),
            "you are not carrying that"
        );
        assert_eq!(
            InventoryError::InvalidSlot(7).to_string(),
            "nothing is bound to slot 7"
        );
        assert_eq!(
            InventoryError::NoArrows(ArrowKind::Fire).to_string(),
            "no fire arrows left in the quiver"
        );
        assert_eq!(
            InventoryError::NoArrows(ArrowKind::Broadhead).to_string(),
            "no broadhead arrows left in the quiver"
        );
        assert_eq!(
            InventoryError::NotOwned(Equip::Bow).to_string(),
            "you do not own the Bow yet"
        );
    }

    #[test]
    fn meat_stacks_to_three_and_is_used_up() {
        let mut inv = Inventory::new();
        assert_eq!(inv.count(&ItemKind::Meat), 0);
        assert_eq!(
            inv.remove(&ItemKind::Meat),
            Err(InventoryError::NotCarried(ItemKind::Meat))
        );
        for n in 1..=MEAT_STACK_LIMIT {
            assert_eq!(inv.add(ItemKind::Meat), Ok(()));
            assert_eq!(inv.count(&ItemKind::Meat), n);
        }
        assert_eq!(MEAT_STACK_LIMIT, 3);
        assert_eq!(
            inv.add(ItemKind::Meat),
            Err(InventoryError::StackFull {
                item: ItemKind::Meat,
                limit: 3
            })
        );
        assert_eq!(inv.remove(&ItemKind::Meat), Ok(()));
        assert_eq!(inv.meat, 2);
        assert_eq!(
            description(&ItemKind::Meat),
            "A lump of meat. Not for you. For the dog, who will love you for exactly six seconds."
        );
    }

    #[test]
    fn inventories_from_before_meat_load_without_any() {
        let mut value = serde_json::to_value(Inventory::new()).unwrap();
        value.as_object_mut().unwrap().remove("meat");
        let back: Inventory = serde_json::from_value(value).unwrap();
        assert_eq!(back, Inventory::new());
        assert_eq!(back.meat, 0);
    }

    #[test]
    fn serde_round_trip() {
        let mut inv = Inventory::new();
        inv.add(ItemKind::Bow).unwrap();
        inv.add_arrows(ArrowKind::Water, 4);
        inv.add(loot("Zlatá mince 🪙", 10)).unwrap();
        inv.add(ItemKind::Meat).unwrap();
        inv.select(3).unwrap();
        let json = serde_json::to_string(&inv).unwrap();
        let back: Inventory = serde_json::from_str(&json).unwrap();
        assert_eq!(back, inv);
    }
}
