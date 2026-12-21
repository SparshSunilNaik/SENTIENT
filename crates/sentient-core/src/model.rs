//! Core data types for the simulated society.

use crate::map::Facing;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub type CitizenId = u32;
pub type BuildingId = u32;
pub type BusinessId = u32;
pub type HouseholdId = u32;
pub type EventId = u64;
/// Money is stored as integer cents to make conservation exact.
pub type Money = i64;

// ---------------------------------------------------------------- buildings

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum BuildingKind {
    House,
    Apartment,
    Grocery,
    Cafe,
    Restaurant,
    Bar,
    Bakery,
    Bookstore,
    Office,
    Workshop,
    TownHall,
    Park,
    Vacant,
    School,
    /// A building site; becomes its target kind when finished.
    Construction,
}

impl BuildingKind {
    pub fn is_residential(self) -> bool {
        matches!(self, BuildingKind::House | BuildingKind::Apartment)
    }
    pub fn is_commercial_lot(self) -> bool {
        !self.is_residential()
            && !matches!(self, BuildingKind::Park | BuildingKind::TownHall | BuildingKind::School | BuildingKind::Construction)
    }
    pub fn label(self) -> &'static str {
        match self {
            BuildingKind::House => "House",
            BuildingKind::Apartment => "Apartments",
            BuildingKind::Grocery => "Grocery",
            BuildingKind::Cafe => "Café",
            BuildingKind::Restaurant => "Restaurant",
            BuildingKind::Bar => "Tavern",
            BuildingKind::Bakery => "Bakery",
            BuildingKind::Bookstore => "Bookshop",
            BuildingKind::Office => "Office",
            BuildingKind::Workshop => "Workshop",
            BuildingKind::TownHall => "Town Hall",
            BuildingKind::Park => "Park",
            BuildingKind::Vacant => "Vacant shopfront",
            BuildingKind::School => "School",
            BuildingKind::Construction => "Building site",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub id: BuildingId,
    pub kind: BuildingKind,
    pub name: String,
    pub street: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub floors: u8,
    pub facing: Facing,
    pub door: (i32, i32),
    pub access: (i32, i32),
    pub style: u32,
    /// Residential units (households) this building can hold.
    pub units: u32,
    /// Daily rent per unit in cents (residential only).
    pub rent: Money,
    pub households: Vec<HouseholdId>,
    pub business: Option<BusinessId>,
    pub capacity: u32,
    /// Set by God Mode / experiments to simulate a blocked entrance.
    pub blocked: bool,
}

// ---------------------------------------------------------------- businesses

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum BizKind {
    Grocery,
    Cafe,
    Restaurant,
    Bar,
    Bakery,
    Bookstore,
    Office,
    Workshop,
    TownHall,
    Park,
    School,
}

impl BizKind {
    pub fn building_kind(self) -> BuildingKind {
        match self {
            BizKind::Grocery => BuildingKind::Grocery,
            BizKind::Cafe => BuildingKind::Cafe,
            BizKind::Restaurant => BuildingKind::Restaurant,
            BizKind::Bar => BuildingKind::Bar,
            BizKind::Bakery => BuildingKind::Bakery,
            BizKind::Bookstore => BuildingKind::Bookstore,
            BizKind::Office => BuildingKind::Office,
            BizKind::Workshop => BuildingKind::Workshop,
            BizKind::TownHall => BuildingKind::TownHall,
            BizKind::Park => BuildingKind::Park,
            BizKind::School => BuildingKind::School,
        }
    }
    pub fn is_public(self) -> bool {
        matches!(self, BizKind::TownHall | BizKind::Park | BizKind::School)
    }
    /// Sells meals that are eaten on the premises.
    pub fn sells_meals(self) -> bool {
        matches!(self, BizKind::Cafe | BizKind::Restaurant | BizKind::Bar | BizKind::Bakery)
    }
    /// Sells take-home food units.
    pub fn sells_groceries(self) -> bool {
        matches!(self, BizKind::Grocery | BizKind::Bakery)
    }
    /// Earns money by exporting work to the outside economy.
    pub fn exports(self) -> bool {
        matches!(self, BizKind::Office | BizKind::Workshop)
    }
    pub fn social_venue(self) -> bool {
        matches!(self, BizKind::Cafe | BizKind::Restaurant | BizKind::Bar | BizKind::Park | BizKind::Bookstore)
    }
    pub fn label(self) -> &'static str {
        self.building_kind().label()
    }
    pub fn job_title(self, manager: bool) -> &'static str {
        if manager {
            return match self {
                BizKind::TownHall => "Town Clerk",
                BizKind::Park => "Head Gardener",
                BizKind::School => "Head Teacher",
                _ => "Owner",
            };
        }
        match self {
            BizKind::Grocery => "Grocer",
            BizKind::Cafe => "Barista",
            BizKind::Restaurant => "Cook",
            BizKind::Bar => "Bartender",
            BizKind::Bakery => "Baker",
            BizKind::Bookstore => "Bookseller",
            BizKind::Office => "Analyst",
            BizKind::Workshop => "Craftsperson",
            BizKind::TownHall => "Civil Servant",
            BizKind::Park => "Gardener",
            BizKind::School => "Teacher",
        }
    }
    /// Opening hours [open, close) in minutes of day.
    pub fn hours(self) -> (u32, u32) {
        match self {
            BizKind::Grocery => (8 * 60, 20 * 60),
            BizKind::Cafe => (7 * 60, 19 * 60),
            BizKind::Restaurant => (11 * 60, 22 * 60),
            BizKind::Bar => (16 * 60, 24 * 60),
            BizKind::Bakery => (6 * 60, 15 * 60),
            BizKind::Bookstore => (10 * 60, 19 * 60),
            BizKind::Office => (9 * 60, 17 * 60),
            BizKind::Workshop => (8 * 60, 16 * 60),
            BizKind::TownHall => (9 * 60, 17 * 60),
            BizKind::Park => (0, 24 * 60),
            BizKind::School => (8 * 60, 15 * 60 + 30),
        }
    }
    /// Units per day bought by visitors from outside town at full quality and demand.
    pub fn visitor_demand(self) -> f32 {
        match self {
            BizKind::Grocery => 40.0,
            BizKind::Cafe => 52.0,
            BizKind::Restaurant => 40.0,
            BizKind::Bar => 30.0,
            BizKind::Bakery => 48.0,
            BizKind::Bookstore => 22.0,
            _ => 0.0,
        }
    }
    pub fn open_weekends(self) -> bool {
        !matches!(self, BizKind::Office | BizKind::TownHall | BizKind::Workshop | BizKind::School)
    }
    pub fn base_staff(self) -> u32 {
        match self {
            BizKind::Grocery => 3,
            BizKind::Cafe => 3,
            BizKind::Restaurant => 4,
            BizKind::Bar => 2,
            BizKind::Bakery => 2,
            BizKind::Bookstore => 2,
            BizKind::Office => 7,
            BizKind::Workshop => 5,
            BizKind::TownHall => 3,
            BizKind::Park => 1,
            BizKind::School => 2,
        }
    }
    /// Base hourly wage in cents.
    pub fn base_wage(self) -> Money {
        match self {
            BizKind::Grocery => 1500,
            BizKind::Cafe => 1400,
            BizKind::Restaurant => 1600,
            BizKind::Bar => 1500,
            BizKind::Bakery => 1500,
            BizKind::Bookstore => 1450,
            BizKind::Office => 2400,
            BizKind::Workshop => 2000,
            BizKind::TownHall => 1900,
            BizKind::Park => 1600,
            BizKind::School => 2100,
        }
    }
    /// Retail price per unit/meal in cents.
    pub fn base_price(self) -> Money {
        match self {
            BizKind::Grocery => 600,
            BizKind::Cafe => 900,
            BizKind::Restaurant => 1800,
            BizKind::Bar => 1200,
            BizKind::Bakery => 700,
            BizKind::Bookstore => 1500,
            _ => 0,
        }
    }
    pub const ALL_PRIVATE: [BizKind; 8] = [
        BizKind::Grocery,
        BizKind::Cafe,
        BizKind::Restaurant,
        BizKind::Bar,
        BizKind::Bakery,
        BizKind::Bookstore,
        BizKind::Office,
        BizKind::Workshop,
    ];
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DayLedger {
    pub day: u64,
    pub revenue: Money,
    pub wages: Money,
    pub supplies: Money,
    pub customers: u32,
    /// Units sold to visitors from outside town.
    pub visitors: u32,
    /// Total units sold (locals + visitors).
    pub units: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BizStatus {
    Open,
    Closed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Business {
    pub id: BusinessId,
    pub name: String,
    pub kind: BizKind,
    pub building: BuildingId,
    pub owner: Option<CitizenId>,
    pub founded_day: u64,
    pub closed_day: Option<u64>,
    pub status: BizStatus,
    pub cash: Money,
    /// Units of goods/meal ingredients on hand. Never negative.
    pub stock: i32,
    pub price: Money,
    pub wage: Money,
    pub employees: Vec<CitizenId>,
    pub target_staff: u32,
    pub applicants: Vec<CitizenId>,
    pub today: DayLedger,
    pub history: VecDeque<DayLedger>,
    pub distress_days: u32,
    /// Customer satisfaction 0..1, influences demand.
    pub quality: f32,
    /// Hours of work delivered today (exporters bill this).
    pub hours_worked_today: f32,
}

impl Business {
    pub fn is_open_at(&self, minute_of_day: u32, weekend: bool) -> bool {
        if self.status != BizStatus::Open {
            return false;
        }
        if weekend && !self.kind.open_weekends() {
            return false;
        }
        let (o, c) = self.kind.hours();
        minute_of_day >= o && minute_of_day < c
    }
    pub fn recent_profit(&self, days: usize) -> Money {
        self.history.iter().rev().take(days).map(|d| d.revenue - d.wages - d.supplies).sum()
    }
}

// ---------------------------------------------------------------- households

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Household {
    pub id: HouseholdId,
    pub name: String,
    pub members: Vec<CitizenId>,
    pub home: Option<BuildingId>,
    /// Food units in the pantry. Never negative.
    pub pantry: i32,
    /// Unpaid rent owed to the housing authority (modelled debt).
    pub arrears: Money,
    pub days_in_arrears: u32,
    pub formed_day: u64,
    /// The household owns its home outright (no rent).
    #[serde(default)]
    pub owned: bool,
}

// ---------------------------------------------------------------- citizens

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Personality {
    pub openness: f32,
    pub conscientiousness: f32,
    pub extraversion: f32,
    pub agreeableness: f32,
    pub stability: f32,
    pub risk: f32,
    pub ambition: f32,
    pub sociability: f32,
}

impl Personality {
    pub fn as_array(&self) -> [f32; 8] {
        [
            self.openness,
            self.conscientiousness,
            self.extraversion,
            self.agreeableness,
            self.stability,
            self.risk,
            self.ambition,
            self.sociability,
        ]
    }
    pub fn similarity(&self, other: &Personality) -> f32 {
        let a = self.as_array();
        let b = other.as_array();
        let d: f32 = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum::<f32>() / 8.0;
        1.0 - d
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Needs {
    /// 100 = fully satisfied, 0 = desperate.
    pub food: f32,
    pub energy: f32,
    pub social: f32,
    pub fun: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Appearance {
    pub skin: u8,
    pub hair: u8,
    pub hair_style: u8,
    pub top: u8,
    pub bottom: u8,
    pub accessory: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionKind {
    Idle,
    Sleep,
    EatHome,
    EatOut,
    BuyGroceries,
    Work,
    Socialize,
    VisitFriend,
    Leisure,
    Relax,
    SeekJob,
    Meetup,
    /// Children and teenagers at school.
    School,
    /// A club's weekly meeting.
    Club,
    /// Evening study or training towards a career change.
    Study,
    /// Seeking out someone to make amends.
    MakeAmends,
    /// Young children playing at home or in the park.
    Play,
}

impl ActionKind {
    pub fn label(self) -> &'static str {
        match self {
            ActionKind::Idle => "Idle",
            ActionKind::Sleep => "Sleeping",
            ActionKind::EatHome => "Eating at home",
            ActionKind::EatOut => "Eating out",
            ActionKind::BuyGroceries => "Buying groceries",
            ActionKind::Work => "Working",
            ActionKind::Socialize => "Socialising",
            ActionKind::VisitFriend => "Visiting a friend",
            ActionKind::Leisure => "Enjoying leisure",
            ActionKind::Relax => "Relaxing at home",
            ActionKind::SeekJob => "Looking for work",
            ActionKind::Meetup => "Meeting a friend",
            ActionKind::School => "At school",
            ActionKind::Club => "At a club meeting",
            ActionKind::Study => "Studying",
            ActionKind::MakeAmends => "Trying to make amends",
            ActionKind::Play => "Playing",
        }
    }
    pub fn code(self) -> u8 {
        self as u8
    }
    /// Activities during which citizens can spontaneously talk to others nearby.
    pub fn sociable(self) -> bool {
        matches!(
            self,
            ActionKind::EatOut
                | ActionKind::Socialize
                | ActionKind::VisitFriend
                | ActionKind::Leisure
                | ActionKind::Meetup
                | ActionKind::Work
                | ActionKind::EatHome
                | ActionKind::Relax
                | ActionKind::BuyGroceries
                | ActionKind::SeekJob
                | ActionKind::School
                | ActionKind::Club
                | ActionKind::MakeAmends
                | ActionKind::Play
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Phase {
    /// Walking along `path` (tile indices); `step` is the next index to move onto.
    Travel { path: Vec<u32>, step: u32 },
    /// Performing the activity inside/at the target until the given tick.
    Perform { until: u64 },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Activity {
    pub kind: ActionKind,
    pub target: Option<BuildingId>,
    pub partner: Option<CitizenId>,
    pub phase: Phase,
    pub started: u64,
    pub commitment: Option<u32>,
    /// Planned duration once arrived.
    pub duration: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Job {
    pub business: BusinessId,
    pub title: String,
    pub wage: Money,
    pub hired_day: u64,
    pub shift_start: u32,
    pub shift_end: u32,
    pub absences: u32,
    pub shifts_worked: u32,
    pub worked_today: bool,
    pub minutes_today: u32,
    pub manager: bool,
    /// 0 junior, 1 senior, 2 lead. Promotions raise pay.
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub last_promotion_day: u64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryKind {
    FirstMeeting,
    DeepTalk,
    Argument,
    Helped,
    WasHelped,
    StoodUp,
    MeetupKept,
    BecameFriends,
    BecameRivals,
    Romance,
    Breakup,
    Hired,
    Fired,
    Quit,
    BusinessOpened,
    BusinessFailed,
    Evicted,
    Moved,
    GoodMeal,
    BadService,
    UnpaidWages,
    Gathering,
    Arrived,
    Gossip,
    Windfall,
    Hardship,
    Born,
    Bereavement,
    Graduated,
    Achieved,
    Setback,
    Promoted,
    Reconciled,
    ClubLife,
    Inherited,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Memory {
    pub tick: u64,
    pub kind: MemoryKind,
    pub participants: Vec<CitizenId>,
    pub location: Option<BuildingId>,
    /// -1 (painful) .. +1 (joyful)
    pub valence: f32,
    /// 0..1 how important it felt at the time.
    pub salience: f32,
    pub summary: String,
    pub event: Option<EventId>,
    /// Times this memory influenced a decision (retrieval reinforces).
    pub recalls: u32,
}

impl Memory {
    /// Current strength: salience decaying with age; salient and emotional memories last longer.
    pub fn strength(&self, now: u64) -> f32 {
        let age_days = (now.saturating_sub(self.tick)) as f32 / crate::time::TICKS_PER_DAY as f32;
        let half_life = 2.0 + 30.0 * self.salience * (0.5 + 0.5 * self.valence.abs()) + 3.0 * self.recalls.min(10) as f32;
        self.salience * 0.5f32.powf(age_days / half_life)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bond {
    None,
    Family,
    Partner,
    Ex,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Relation {
    /// 0..1 how well they know each other.
    pub familiarity: f32,
    /// -1..1 how much they like each other.
    pub affinity: f32,
    /// 0..1 how much they rely on the other.
    pub trust: f32,
    /// 0..1 romantic attraction (adults only).
    pub romance: f32,
    pub bond: Bond,
    pub interactions: u32,
    pub arguments: u32,
    pub last_tick: u64,
    pub since_tick: u64,
}

impl Relation {
    pub fn new(now: u64) -> Self {
        Relation {
            familiarity: 0.0,
            affinity: 0.0,
            trust: 0.3,
            romance: 0.0,
            bond: Bond::None,
            interactions: 0,
            arguments: 0,
            last_tick: now,
            since_tick: now,
        }
    }
    pub fn label(&self) -> &'static str {
        match self.bond {
            Bond::Partner => return "Partner",
            Bond::Family => return "Family",
            _ => {}
        }
        if self.affinity <= -0.35 && self.arguments >= 2 {
            "Rival"
        } else if self.affinity >= 0.65 && self.familiarity >= 0.7 {
            "Close friend"
        } else if self.affinity >= 0.4 && self.familiarity >= 0.45 {
            "Friend"
        } else if self.bond == Bond::Ex {
            "Ex-partner"
        } else if self.familiarity >= 0.08 {
            "Acquaintance"
        } else {
            "Stranger"
        }
    }
    pub fn is_friend(&self) -> bool {
        matches!(self.label(), "Friend" | "Close friend" | "Partner" | "Family") && self.affinity > 0.2
    }
    pub fn is_rival(&self) -> bool {
        self.label() == "Rival"
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum GoalKind {
    FindJob,
    BetterJob,
    SaveMoney,
    OpenBusiness,
    MakeFriends,
    FindPartner,
    CheaperHome,
    Rest,
}

impl GoalKind {
    pub fn label(self) -> &'static str {
        match self {
            GoalKind::FindJob => "Find a job",
            GoalKind::BetterJob => "Find a better job",
            GoalKind::SaveMoney => "Build up savings",
            GoalKind::OpenBusiness => "Open a business",
            GoalKind::MakeFriends => "Make new friends",
            GoalKind::FindPartner => "Find a partner",
            GoalKind::CheaperHome => "Find a cheaper home",
            GoalKind::Rest => "Recover from burnout",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Goal {
    pub kind: GoalKind,
    /// 0..1 how strongly the citizen wants it.
    pub priority: f32,
    pub since_day: u64,
    pub progress: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Commitment {
    pub id: u32,
    pub with: CitizenId,
    pub building: BuildingId,
    pub at_tick: u64,
    pub made_tick: u64,
    pub arrived: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Factor {
    pub name: String,
    pub value: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Candidate {
    pub action: ActionKind,
    pub target: Option<BuildingId>,
    pub partner: Option<CitizenId>,
    pub score: f32,
    pub factors: Vec<Factor>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionRecord {
    pub tick: u64,
    pub chosen: ActionKind,
    pub target: Option<BuildingId>,
    pub candidates: Vec<Candidate>,
    pub constraints: Vec<String>,
    /// Plain-language summary built from the scored factors (schema 2).
    #[serde(default)]
    pub summary: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum LifeStatus {
    Active,
    Departed,
    Deceased,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Citizen {
    pub id: CitizenId,
    pub first_name: String,
    pub last_name: String,
    pub age: u32,
    /// Day of year (0..DAYS_PER_YEAR) on which the citizen ages.
    pub birthday: u32,
    pub status: LifeStatus,
    pub arrived_day: u64,
    pub personality: Personality,
    pub appearance: Appearance,
    pub household: HouseholdId,
    pub job: Option<Job>,
    /// Preferred line of work.
    pub vocation: BizKind,
    pub skill: f32,
    pub money: Money,
    pub needs: Needs,
    pub mood: f32,
    pub stress: f32,
    pub x: i32,
    pub y: i32,
    pub inside: Option<BuildingId>,
    pub activity: Activity,
    pub goals: Vec<Goal>,
    pub commitments: Vec<Commitment>,
    pub memories: Vec<Memory>,
    pub relations: BTreeMap<CitizenId, Relation>,
    pub reputation: f32,
    pub venue_pref: BTreeMap<BuildingId, f32>,
    pub decisions: VecDeque<DecisionRecord>,
    pub timeline: VecDeque<EventId>,
    pub job_satisfaction: f32,
    pub days_unemployed: u32,
    pub days_broke: u32,
    pub last_talk: u64,
    pub retired: bool,
    /// Accumulated intent to leave town (0..1).
    pub restlessness: f32,
    pub decision_count: u64,
    pub path_failures: u32,
    pub last_job_search: u64,
    /// Buildings that recently proved unreachable: (building, until_tick).
    pub unreachable: Vec<(BuildingId, u64)>,
    // ---- added in world schema 2 (all default for older saves)
    #[serde(default)]
    pub values: Values,
    #[serde(default)]
    pub interests: Vec<Interest>,
    #[serde(default)]
    pub ambitions: Vec<Ambition>,
    #[serde(default)]
    pub beliefs: Vec<Belief>,
    #[serde(default)]
    pub parents: Vec<CitizenId>,
    #[serde(default)]
    pub children: Vec<CitizenId>,
    /// Day of birth if born in town.
    #[serde(default)]
    pub born_day: Option<u64>,
    #[serde(default)]
    pub died_day: Option<u64>,
    #[serde(default)]
    pub education: Education,
    #[serde(default)]
    pub job_history: Vec<JobSpan>,
    #[serde(default)]
    pub home_history: Vec<HomeSpan>,
    #[serde(default)]
    pub clubs: Vec<ClubId>,
    /// Peak savings ever held (financial milestones).
    #[serde(default)]
    pub peak_money: Money,
}

pub type ClubId = u32;

/// What a resident cares about in life. Each value changes concrete choices.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Values {
    pub family: f32,
    pub wealth: f32,
    pub status: f32,
    pub community: f32,
    pub security: f32,
    pub adventure: f32,
}

impl Values {
    pub fn is_unset(&self) -> bool {
        self.family == 0.0
            && self.wealth == 0.0
            && self.status == 0.0
            && self.community == 0.0
            && self.security == 0.0
            && self.adventure == 0.0
    }
    pub fn top(&self) -> (&'static str, f32) {
        let v = [
            ("family", self.family),
            ("wealth", self.wealth),
            ("status", self.status),
            ("community", self.community),
            ("security", self.security),
            ("adventure", self.adventure),
        ];
        v.into_iter().fold(("family", -1.0), |a, b| if b.1 > a.1 { b } else { a })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Interest {
    Reading,
    Music,
    Sport,
    Gardening,
    Cooking,
    Games,
}

impl Interest {
    pub const ALL: [Interest; 6] =
        [Interest::Reading, Interest::Music, Interest::Sport, Interest::Gardening, Interest::Cooking, Interest::Games];
    pub fn label(self) -> &'static str {
        match self {
            Interest::Reading => "reading",
            Interest::Music => "music",
            Interest::Sport => "sport",
            Interest::Gardening => "gardening",
            Interest::Cooking => "cooking",
            Interest::Games => "board games",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmbitionKind {
    BuyHome,
    BuildSavings,
    OpenBusiness,
    Promotion,
    ChangeCareer,
    StartFamily,
    Reconcile,
    RecoverFromHardship,
}

impl AmbitionKind {
    pub fn label(self) -> &'static str {
        match self {
            AmbitionKind::BuyHome => "Buy a home",
            AmbitionKind::BuildSavings => "Build up savings",
            AmbitionKind::OpenBusiness => "Open a business",
            AmbitionKind::Promotion => "Earn a promotion",
            AmbitionKind::ChangeCareer => "Change career",
            AmbitionKind::StartFamily => "Start a family",
            AmbitionKind::Reconcile => "Make peace with someone",
            AmbitionKind::RecoverFromHardship => "Get back on their feet",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum AmbitionStatus {
    Active,
    Achieved,
    Failed,
    Abandoned,
}

/// A long-term goal pursued across days, seasons or years.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Ambition {
    pub kind: AmbitionKind,
    pub status: AmbitionStatus,
    pub started_day: u64,
    pub deadline_day: u64,
    pub ended_day: Option<u64>,
    pub progress: f32,
    /// Money target, person or vocation index depending on kind.
    pub target_amount: Money,
    pub target_person: Option<CitizenId>,
    pub target_vocation: Option<BizKind>,
    pub attempts: u32,
    /// Why it was adopted (shown in the UI).
    pub reason: String,
    /// How it ended.
    pub outcome: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BeliefKind {
    /// A recorded event (witnessed, heard, or read in The Sentinel).
    News,
    /// Speculation that a business is in trouble.
    RumourStruggling,
    /// Speculation that two people are romantically involved.
    RumourRomance,
    /// Speculation that someone is short of money.
    RumourHardship,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BeliefSource {
    Witnessed,
    Heard,
    Newspaper,
}

/// Something a resident believes. News is tied to a recorded event; rumours are guesses
/// that may later be confirmed or turn out false.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Belief {
    pub key: u64,
    pub kind: BeliefKind,
    pub event: Option<EventId>,
    pub subject: Option<CitizenId>,
    pub subject2: Option<CitizenId>,
    pub business: Option<BusinessId>,
    pub confidence: f32,
    pub source: BeliefSource,
    pub from: Option<CitizenId>,
    pub tick: u64,
    pub hops: u8,
    pub importance: u8,
    /// None = unresolved, Some(true) confirmed by events, Some(false) proved wrong.
    pub confirmed: Option<bool>,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Education {
    pub school_days: u32,
    /// 0 none recorded, 1 schooling begun, 2 finished school, 3 retrained as adult.
    pub level: u8,
    pub graduated_day: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct JobSpan {
    pub business: BusinessId,
    pub name: String,
    pub title: String,
    pub from_day: u64,
    pub to_day: Option<u64>,
    pub ended: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HomeSpan {
    pub building: BuildingId,
    pub name: String,
    pub from_day: u64,
    pub to_day: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Club {
    pub id: ClubId,
    pub name: String,
    pub interest: Interest,
    pub founder: CitizenId,
    pub members: Vec<CitizenId>,
    pub venue: BuildingId,
    pub weekday: u32,
    pub hour: u32,
    pub founded_day: u64,
    pub meetings: u32,
    pub last_attendance: u32,
    pub weak_meetings: u32,
    pub active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Construction {
    pub building: BuildingId,
    pub target: BuildingKind,
    pub target_name: String,
    pub started_day: u64,
    pub finish_day: u64,
    pub units: u32,
    pub floors: u8,
    pub reason: String,
}

impl Citizen {
    pub fn name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
    pub fn active(&self) -> bool {
        self.status == LifeStatus::Active
    }
    pub fn occupation(&self, businesses: &[Business]) -> String {
        if let Some(j) = &self.job {
            let b = &businesses[j.business as usize];
            format!("{} at {}", j.title, b.name)
        } else if self.retired {
            "Retired".into()
        } else {
            "Unemployed".into()
        }
    }
    pub fn has_goal(&self, k: GoalKind) -> bool {
        self.goals.iter().any(|g| g.kind == k)
    }
    pub fn partner(&self) -> Option<CitizenId> {
        self.relations.iter().find(|(_, r)| r.bond == Bond::Partner).map(|(id, _)| *id)
    }
}

// ---------------------------------------------------------------- events

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    WorldFounded,
    Arrival,
    Departure,
    Hired,
    Fired,
    Quit,
    Layoff,
    Retired,
    BusinessOpened,
    BusinessClosed,
    PriceChange,
    WagesUnpaid,
    FirstMeeting,
    Friendship,
    Rivalry,
    Argument,
    Romance,
    Breakup,
    MovedIn,
    Evicted,
    Relocated,
    Helped,
    StoodUp,
    MeetupKept,
    Birthday,
    Gathering,
    Weather,
    Intervention,
    Milestone,
    Gossip,
    Birth,
    Death,
    Inheritance,
    Graduation,
    MovedOut,
    AmbitionAchieved,
    AmbitionFailed,
    AmbitionAbandoned,
    HomePurchase,
    Promotion,
    CareerChange,
    Reconciled,
    ClubFounded,
    ClubMeeting,
    ClubDissolved,
    ConstructionStarted,
    ConstructionFinished,
    Renovation,
    RumourConfirmed,
    RumourDisproved,
}

impl EventKind {
    pub fn label(self) -> &'static str {
        match self {
            EventKind::WorldFounded => "Founding",
            EventKind::Arrival => "Arrival",
            EventKind::Departure => "Departure",
            EventKind::Hired => "Hired",
            EventKind::Fired => "Dismissal",
            EventKind::Quit => "Resignation",
            EventKind::Layoff => "Layoff",
            EventKind::Retired => "Retirement",
            EventKind::BusinessOpened => "Business opened",
            EventKind::BusinessClosed => "Business closed",
            EventKind::PriceChange => "Prices",
            EventKind::WagesUnpaid => "Unpaid wages",
            EventKind::FirstMeeting => "First meeting",
            EventKind::Friendship => "Friendship",
            EventKind::Rivalry => "Rivalry",
            EventKind::Argument => "Argument",
            EventKind::Romance => "Romance",
            EventKind::Breakup => "Breakup",
            EventKind::MovedIn => "Moved in",
            EventKind::Evicted => "Eviction",
            EventKind::Relocated => "Relocation",
            EventKind::Helped => "Kindness",
            EventKind::StoodUp => "Broken promise",
            EventKind::MeetupKept => "Meetup",
            EventKind::Birthday => "Birthday",
            EventKind::Gathering => "Gathering",
            EventKind::Weather => "Weather",
            EventKind::Intervention => "Intervention",
            EventKind::Milestone => "Milestone",
            EventKind::Gossip => "Gossip",
            EventKind::Birth => "Birth",
            EventKind::Death => "Death",
            EventKind::Inheritance => "Inheritance",
            EventKind::Graduation => "Graduation",
            EventKind::MovedOut => "Leaving home",
            EventKind::AmbitionAchieved => "Dream achieved",
            EventKind::AmbitionFailed => "Setback",
            EventKind::AmbitionAbandoned => "Change of heart",
            EventKind::HomePurchase => "Home purchase",
            EventKind::Promotion => "Promotion",
            EventKind::CareerChange => "Career change",
            EventKind::Reconciled => "Reconciliation",
            EventKind::ClubFounded => "New club",
            EventKind::ClubMeeting => "Club meeting",
            EventKind::ClubDissolved => "Club disbanded",
            EventKind::ConstructionStarted => "Construction",
            EventKind::ConstructionFinished => "New building",
            EventKind::Renovation => "Renovation",
            EventKind::RumourConfirmed => "Rumour confirmed",
            EventKind::RumourDisproved => "Rumour disproved",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub id: EventId,
    pub tick: u64,
    pub kind: EventKind,
    /// 0..100; >= 40 is newsworthy.
    pub importance: u8,
    pub actors: Vec<CitizenId>,
    pub building: Option<BuildingId>,
    pub business: Option<BusinessId>,
    pub amount: Option<Money>,
    pub text: String,
}

// ---------------------------------------------------------------- weather

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Snow,
    Fog,
}

impl WeatherKind {
    pub fn label(self) -> &'static str {
        match self {
            WeatherKind::Clear => "Clear",
            WeatherKind::Cloudy => "Overcast",
            WeatherKind::Rain => "Rain",
            WeatherKind::Storm => "Storm",
            WeatherKind::Snow => "Snow",
            WeatherKind::Fog => "Fog",
        }
    }
    /// How unpleasant being outdoors is, 0..1.
    pub fn outdoor_penalty(self) -> f32 {
        match self {
            WeatherKind::Clear => 0.0,
            WeatherKind::Cloudy => 0.1,
            WeatherKind::Fog => 0.2,
            WeatherKind::Rain => 0.5,
            WeatherKind::Snow => 0.45,
            WeatherKind::Storm => 0.9,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Weather {
    pub kind: WeatherKind,
    /// Degrees Celsius.
    pub temperature: f32,
    pub since_tick: u64,
    pub intensity: f32,
}
