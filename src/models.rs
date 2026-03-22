use tabled::Tabled;

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: i64,
    pub task: String,
    pub hours: f64,
    pub rate: f64,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct ActiveTimer {
    pub id: i64,
    pub task: String,
    pub rate: f64,
    pub note: Option<String>,
    pub started_at: String,
}

#[derive(Tabled)]
pub struct EntryRow {
    #[tabled(rename = "ID")]
    pub id: i64,
    #[tabled(rename = "Task")]
    pub task: String,
    #[tabled(rename = "Hours")]
    pub hours: String,
    #[tabled(rename = "Rate")]
    pub rate: String,
    #[tabled(rename = "Total")]
    pub total: String,
    #[tabled(rename = "Note")]
    pub note: String,
    #[tabled(rename = "Date")]
    pub date: String,
}

#[derive(Tabled)]
pub struct SummaryRow {
    #[tabled(rename = "Task")]
    pub task: String,
    #[tabled(rename = "Total Hours")]
    pub total_hours: String,
    #[tabled(rename = "Avg Rate")]
    pub avg_rate: String,
    #[tabled(rename = "Total Earned")]
    pub total_earned: String,
    #[tabled(rename = "Entries")]
    pub entries: i64,
}
