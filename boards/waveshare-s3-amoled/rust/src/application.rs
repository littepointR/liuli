pub type BoardApp = liuli_alarms::AlarmApp<{ liuli_alarms::viewport_for(super::HEIGHT as u16) }>;
pub fn model(height: u16) -> liuli_alarms::Model {
    liuli_alarms::Model::new(height)
}
