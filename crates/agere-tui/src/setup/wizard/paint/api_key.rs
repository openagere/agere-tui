//! The API key screen: the key-generation link, the
//! masked paste card, and the validation feedback.

use ratatui::Frame;
use ratatui::layout::Rect;

use super::panel::{Hint, Row, Subtitle, render};
use crate::app::App;
use crate::setup::wizard::{InputCard, OnboardingState, ValidationState};

/// The configuration docs the "Learn more" footer opens.
const DOCS_LINK: &str =
    "https://github.com/openagere/agere/blob/main/docs/reference/configuration.md";

/// Draw the API key input screen.
pub(super) fn draw(
    app: &mut App,
    wizard: &mut OnboardingState,
    f: &mut Frame,
    area: Rect,
    puppy_frame: &str,
) {
    let provider = &wizard.context.provider;
    let provider_name = title_provider_name(&provider.name);
    if let Some(reason) = wizard.context.credentials_unavailable_reason() {
        let title = if provider_name.is_empty() {
            "API key setup unavailable".to_owned()
        } else {
            format!("{provider_name} setup unavailable")
        };
        let rows = vec![
            Row::Blank(1),
            Row::Feedback(ValidationState::Invalid(reason.to_owned())),
            Row::Blank(2),
            Row::Text("Learn more about Agere configurations".into()),
            Row::Link(DOCS_LINK.to_owned()),
            Row::Blank(2),
            Row::Hint(Hint::Keys(&[crate::hints::BACK])),
        ];
        render(
            app,
            wizard,
            f,
            area,
            puppy_frame,
            &title,
            Subtitle::Text("No credential setup method is available for this provider.".into()),
            &rows,
        );
        return;
    }
    let input = wizard.api_key_input.clone();
    // The key link exists only for the agere provider when the account
    // service is ready and points at `{agere_base_url}/code/extensions?focus=key`.
    let agere = wizard.context.shows_account_key_link();
    let provider_link = agere.then(|| {
        format!(
            "{}/code/extensions?focus=key",
            wizard.context.agere_base_url.trim_end_matches('/')
        )
    });
    let subtitle = if agere {
        "Visit Agere to generate or copy your Agere key".to_owned()
    } else if provider_name.is_empty() {
        "Use the API key issued by your provider".to_owned()
    } else {
        format!("Use the API key issued by {provider_name}")
    };
    let title = if provider_name.is_empty() {
        "Get your API key".to_owned()
    } else {
        format!("Get your {provider_name} API key")
    };
    // The optional provider link sits two blank rows above the card; without
    // it the card follows the subtitle's single blank row. Unlike the
    // custom-domain screen, the validation row is always reserved (empty
    // when there is nothing to say),
    // so the layout never shifts when a message appears; the docs rows keep
    // the two blank rows every panel screen uses after the last content row.
    let feedback = Row::Feedback(input.validation.clone());
    let mut rows = vec![Row::Blank(1)];
    if let Some(link) = provider_link {
        rows.push(Row::Link(link));
        rows.push(Row::Blank(2));
    } else if !provider.api_key_env_var.is_empty() {
        rows.push(Row::Text(format!(
            "Environment variable: {}",
            provider.api_key_env_var
        )));
        rows.push(Row::Blank(1));
    }
    rows.push(Row::InputCard {
        input,
        focused: true,
        title: "Paste API key",
        placeholder: "",
        secure: true,
        card: InputCard::ApiKey,
    });
    rows.push(Row::Blank(1));
    rows.push(feedback);
    if let Some(env_var) = &wizard.context.shell_key_override {
        rows.push(Row::Blank(1));
        rows.push(Row::Feedback(ValidationState::Warning(
            super::options::shell_override_notice(env_var),
        )));
    }
    rows.push(Row::Blank(2));
    rows.push(Row::Text("Learn more about Agere configurations".into()));
    rows.push(Row::Link(DOCS_LINK.to_owned()));
    render(
        app,
        wizard,
        f,
        area,
        puppy_frame,
        &title,
        Subtitle::Text(subtitle),
        &rows,
    );
}

/// The provider's display name, first letter uppercased.
fn title_provider_name(name: &str) -> String {
    if name == "deepseek" {
        return "DeepSeek".into();
    }
    let mut name = name.to_owned();
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    name
}
