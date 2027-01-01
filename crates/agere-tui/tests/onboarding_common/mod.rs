//! Onboarding helpers shared by the isolated tests.

pub mod fake_server;
pub mod keys;
pub mod mock;
pub mod sandbox;
pub mod status;

pub fn account_wizard() -> agere_tui::setup::wizard::OnboardingState {
    let mut wizard = agere_tui::setup::wizard::OnboardingState::default();
    agere_tui::setup::wizard::seed(&mut wizard, &status::default_status());
    wizard
}
