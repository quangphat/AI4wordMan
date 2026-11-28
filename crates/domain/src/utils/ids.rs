use uuid::Uuid;

/// New random identifier for Workspaces, Tasks and Approvals.
pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}
