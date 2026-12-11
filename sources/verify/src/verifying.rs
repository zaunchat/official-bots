//! Verifying a member: starting their challenge (a button press, a code in a picture, a picture
//! pick or the question), judging what they answer, counting failed tries into a cooldown,
//! and giving the Verified role, after which everything kept about them is deleted.

use std::time::Duration;

use zaun_bot::prelude::*;

use crate::challenge::{self, Failed, Kind};
use crate::components::{code, other, pick};
use crate::store::Pending;
use crate::{Verify, captcha, clock, staff_log, text, upload};

/// The timer that kicks member `id` if they are still unverified.
#[must_use]
pub fn kick_timer(id: &str) -> String {
    format!("kick:{id}")
}

/// A wait in words ("4 minutes 10 seconds").
#[must_use]
pub fn wait_words(ms: u64) -> String {
    zaun_bot::duration::describe(Duration::from_millis(ms.max(1000)), 2)
}

/// **Verify** or **Another kind of challenge** (`accessible`) pressed: gives the member their
/// challenge, replacing one they had.
///
/// # Errors
/// A sentence for the member: not set up, already cooling down, or the host refused.
pub fn start(
    bot: &mut Verify,
    ctx: &Context,
    click: &ComponentInteraction,
    accessible: bool,
) -> Result {
    let s = bot.db.settings();
    let role = s.role.clone().ok_or(text::NOT_SET_UP)?;
    let who = click.member();
    if who.is_bot() {
        return Err("Bots don't need verifying.".into());
    }
    if who.has_role(&role) {
        finish(bot, ctx, &who.member_id);
        click.reply(CreateReply::new().content(text::ALREADY).ephemeral(true))?;
        return Ok(());
    }
    let now = clock::now_ms();
    if let Some(wait) = bot.db.tries(&who.member_id).wait(now) {
        return Err(format!(
            "You're out of tries for now. Try again in {}.",
            wait_words(wait)
        )
        .into());
    }
    let raid = bot.raid_on();
    let kind = challenge::pick(s.challenge, s.has_question(), raid, accessible);
    drop_pending(bot, ctx, &who.member_id);
    let expires_at = now + s.expires_ms();
    let mut pending = Pending {
        kind,
        answer: String::new(),
        expires_at,
        message: None,
    };
    match kind {
        Kind::Button => {
            grant(bot, ctx, who, kind)?;
            click.reply(CreateReply::new().content(text::VERIFIED).ephemeral(true))?;
            return Ok(());
        }
        Kind::Captcha => {
            let code = captcha::code(&mut bot.rng, captcha::length(raid));
            let png = captcha::render(&code, &mut bot.rng);
            let file =
                upload::file(click.channel_id(), "code.png", "image/png", &png).map_err(|e| {
                    ctx.log().info(format!("captcha not uploaded: {}", e.code));
                    format!(
                        "I couldn't make your picture ({}). Try **Another kind of challenge**, \
                         or tell the staff.",
                        e.code
                    )
                })?;
            pending.answer = code;
            let buttons = CreateActionRow::buttons([
                CreateButton::primary(code::custom_id(&who.member_id), "Enter the code"),
                CreateButton::secondary(other::NAME, "Can't read it? Another challenge"),
            ]);
            let message = CreateReply::new()
                .content(text::captcha_prompt(&who.member_id, s.expires_min))
                .attachment(file)
                .row(buttons);
            let posted = click.reply(message)?;
            pending.message = posted.map(|m| (click.channel_id().to_owned(), m));
        }
        Kind::Emoji => {
            let p = challenge::new_pick(&mut bot.rng, challenge::things_shown(raid));
            pending.answer = p.answer.to_owned();
            click.reply(pick::message(&who.member_id, &p, None))?;
        }
        Kind::Question => {
            let question = s.question.clone().unwrap_or_default();
            click.show_modal(crate::components::answer::question_form(
                &who.member_id,
                &question,
            ))?;
        }
    }
    if let Err(e) = bot.db.save_pending(&who.member_id, &pending) {
        ctx.log().info(format!("challenge not saved: {}", e.code));
        return Err(text::NOT_SAVED.into());
    }
    Ok(())
}

/// How an answer went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Right: the role is given.
    Verified,
    /// Wrong, with this many tries left.
    Left(u32),
    /// Wrong, and no tries left before this (Unix ms).
    OutOfTries(u64),
    /// Too late.
    Expired,
    /// No challenge is open.
    NoChallenge,
    /// Someone pressed another member's challenge.
    NotYours,
    /// Right, but the role could not be given (the sentence says why).
    Failed(String),
}

impl Answer {
    /// What the member reads.
    #[must_use]
    pub fn say(&self) -> String {
        match self {
            Self::Verified => text::VERIFIED.to_owned(),
            Self::Left(1) => "That's not it. You have 1 more try.".to_owned(),
            Self::Left(n) => format!("That's not it. You have {n} more tries."),
            Self::OutOfTries(until) => format!(
                "That's not it, and you're out of tries. You can try again in {}.",
                wait_words(until.saturating_sub(clock::now_ms()))
            ),
            Self::Expired => "That challenge expired. Press **Verify** for a new one.".to_owned(),
            Self::NoChallenge => {
                "That challenge is over. Press **Verify** for a new one.".to_owned()
            }
            Self::NotYours => {
                "This challenge is someone else's. Press **Verify** to get your own.".to_owned()
            }
            Self::Failed(why) => why.clone(),
        }
    }
}

/// Judges `given` from `who` for the challenge of member `owner`.
pub fn answer(bot: &mut Verify, ctx: &Context, who: &Member, owner: &str, given: &str) -> Answer {
    if who.member_id != owner {
        return Answer::NotYours;
    }
    let Some(p) = bot.db.pending(owner) else {
        return Answer::NoChallenge;
    };
    let now = clock::now_ms();
    if p.expires_at <= now {
        drop_pending(bot, ctx, owner);
        return Answer::Expired;
    }
    let s = bot.db.settings();
    let right = match p.kind {
        Kind::Button => true,
        Kind::Captcha => captcha::matches(&p.answer, given),
        Kind::Emoji => p.answer == given,
        Kind::Question => challenge::answer_accepted(&s.answers, given),
    };
    if right {
        return match grant(bot, ctx, who, p.kind) {
            Ok(()) => Answer::Verified,
            Err(why) => Answer::Failed(why),
        };
    }
    let mut tries = bot.db.tries(owner);
    let limit = challenge::tries_allowed(s.attempts, bot.raid_on());
    let outcome = tries.fail(limit, s.cooldown_ms(), now);
    bot.db.save_tries(owner, &tries);
    match outcome {
        Failed::Left(n) => Answer::Left(n),
        Failed::CooledDown(until) => {
            drop_pending(bot, ctx, owner);
            staff_log::note(
                &bot.db,
                ctx,
                staff_log::WARN,
                "Out of tries",
                &format!(
                    "{} failed {} and waits {} before trying again.",
                    mention::member(owner),
                    p.kind.describe(),
                    wait_words(until - now)
                ),
            );
            Answer::OutOfTries(until)
        }
    }
}

/// Gives `who` the Verified role, then forgets everything about them and logs it.
///
/// # Errors
/// A sentence for the member when the role can't be given.
pub fn grant(bot: &mut Verify, ctx: &Context, who: &Member, kind: Kind) -> Result<(), String> {
    let role = bot
        .db
        .settings()
        .role
        .ok_or_else(|| text::NOT_SET_UP.to_owned())?;
    if let Err(e) = who.roles().add(&role) {
        ctx.log()
            .info(format!("Verified role not given: {}", e.code));
        staff_log::note(
            &bot.db,
            ctx,
            staff_log::BAD,
            "Couldn't give the role",
            &format!(
                "{} passed, but I couldn't give them {} ({}). My role must be above it, with \
                 Manage Roles.",
                mention::member(&who.member_id),
                mention::role(&role),
                e.code
            ),
        );
        return Err(format!(
            "You passed, but I couldn't give you the role ({}). The staff have been told.",
            e.code
        ));
    }
    finish(bot, ctx, &who.member_id);
    staff_log::note(
        &bot.db,
        ctx,
        staff_log::GOOD,
        "Verified",
        &format!(
            "{} passed {}.",
            mention::member(&who.member_id),
            kind.describe()
        ),
    );
    Ok(())
}

/// Forgets member `id`'s challenge (deleting its picture), tries and kick.
pub fn finish(bot: &mut Verify, ctx: &Context, id: &str) {
    drop_pending(bot, ctx, id);
    bot.db.drop_tries(id);
    let _ = bot.timers.cancel(&kick_timer(id));
}

/// Forgets member `id`'s open challenge and deletes its picture message.
pub fn drop_pending(bot: &Verify, ctx: &Context, id: &str) {
    if let Some(p) = bot.db.pending(id) {
        if let Some((channel, message)) = p.message
            && let Err(e) = ctx.channel(channel).messages().delete(&message)
        {
            ctx.log().info(format!("picture not deleted: {}", e.code));
        }
        bot.db.drop_pending(id);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing::{self, Call};
    use zaun_bot::types::HostError;

    use super::*;
    use crate::challenge::Kind;
    use crate::components;
    use crate::store::RaidState;
    use crate::testkit::{Kit, LOG, PANEL, ROLE, answers, click, ctx, form, member, named};

    const T0: u64 = 1_000_000_000;

    fn refused(code: &str) -> HostError {
        HostError {
            code: code.to_owned(),
            detail: None,
            retry_after_ms: None,
        }
    }

    fn press(kit: &mut Kit, custom_id: &str, who: &Member) -> Result {
        let c = click(custom_id, who);
        let (name, args) = zaun_bot::custom_id::split(custom_id);
        let ctx = ctx();
        match name {
            "v" => components::verify::run(&mut kit.bot, &ctx, &c, args),
            "a" => components::other::run(&mut kit.bot, &ctx, &c, args),
            "c" => components::code::run(&mut kit.bot, &ctx, &c, args),
            "p" => components::pick::run(&mut kit.bot, &ctx, &c, args),
            _ => Ok(()),
        }
    }

    fn send(kit: &mut Kit, custom_id: &str, who: &Member, typed: &str) -> Result {
        let f = form(custom_id, who, typed);
        let (_, args) = zaun_bot::custom_id::split(custom_id);
        components::answer::run(&mut kit.bot, &ctx(), &f, args)
    }

    fn gave_role(calls: &[Call], who: &str) -> bool {
        named(calls, "community.add_role")
            .iter()
            .any(|c| c.args == [format!("{who:?}"), format!("{ROLE:?}")])
    }

    fn logged(calls: &[Call], what: &str) -> bool {
        named(calls, "messages.send")
            .iter()
            .any(|c| c.args[0] == format!("{LOG:?}") && c.args[1].contains(what))
    }

    #[test]
    fn a_button_press_verifies_at_once() {
        let mut kit = Kit::ready(T0, |_| {});
        press(&mut kit, "v", &member("M1", &[])).unwrap();
        let calls = testing::calls();
        assert!(gave_role(&calls, "M1"));
        assert!(answers(&calls).contains("You're verified"));
        assert!(answers(&calls).contains("EPHEMERAL"), "{}", answers(&calls));
        assert!(logged(&calls, "Verified"));
        assert!(kit.bot.db.pending("M1").is_none());
    }

    #[test]
    fn verified_members_and_an_unset_bot_give_no_challenge() {
        let mut kit = Kit::ready(T0, |_| {});
        press(&mut kit, "v", &member("M1", &[ROLE])).unwrap();
        let calls = testing::calls();
        assert!(named(&calls, "community.add_role").is_empty());
        assert!(answers(&calls).contains("already verified"));

        let mut bare = Kit::new(T0);
        let err = press(&mut bare, "v", &member("M1", &[])).unwrap_err();
        assert!(err.message().contains("isn't set up"));
    }

    fn start_captcha(kit: &mut Kit, who: &str) -> String {
        testing::answer(
            "interactions.respond",
            Ok::<Option<String>, HostError>(Some("PIC".to_owned())),
        );
        press(kit, "v", &member(who, &[])).unwrap();
        kit.bot.db.pending(who).unwrap().answer
    }

    #[test]
    fn the_picture_challenge_is_posted_for_the_member_and_answered_in_a_form() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Captcha);
        let code = start_captcha(&mut kit, "M1");
        assert_eq!(code.chars().count(), 5);
        let uploads = crate::upload::taken();
        assert_eq!(uploads.len(), 1);
        assert_eq!(
            (uploads[0].0.as_str(), uploads[0].1.as_str()),
            (PANEL, "code.png")
        );
        let calls = testing::calls();
        let posted = answers(&calls);
        // Not ephemeral: an ephemeral answer can't carry the picture.
        assert!(!posted.contains("EPHEMERAL"), "{posted}");
        assert!(posted.contains("\"UP1\""), "{posted}");
        assert!(
            posted.contains("c:M1") && posted.contains("<@M1>"),
            "{posted}"
        );
        let p = kit.bot.db.pending("M1").unwrap();
        assert_eq!(p.kind, Kind::Captcha);
        assert_eq!(p.message, Some((PANEL.to_owned(), "PIC".to_owned())));
        assert_eq!(p.expires_at, T0 + 5 * 60_000);

        // Someone else can't open its form; the member can.
        let err = press(&mut kit, "c:M1", &member("M2", &[])).unwrap_err();
        assert!(err.message().contains("someone else's"));
        press(&mut kit, "c:M1", &member("M1", &[])).unwrap();
        assert!(answers(&testing::calls()).contains("Modal"));

        // A wrong code costs a try; the right one, typed loosely, verifies.
        send(&mut kit, "m:M1", &member("M1", &[]), "nope").unwrap();
        let calls = testing::calls();
        assert!(answers(&calls).contains("2 more tries"));
        assert!(!gave_role(&calls, "M1"));
        assert!(send(&mut kit, "m:M1", &member("M2", &[]), &code).is_err());
        assert!(!gave_role(&testing::calls(), "M2"));
        send(&mut kit, "m:M1", &member("M1", &[]), &code.to_lowercase()).unwrap();
        let calls = testing::calls();
        assert!(gave_role(&calls, "M1"));
        let deleted = named(&calls, "messages.delete");
        assert_eq!(deleted[0].args, ["\"PANEL\"", "\"PIC\""]);
        assert!(kit.bot.db.pending("M1").is_none());
        assert_eq!(kit.bot.db.tries("M1"), crate::challenge::Tries::default());
    }

    #[test]
    fn running_out_of_tries_cools_the_member_down() {
        let mut kit = Kit::ready(T0, |s| {
            s.challenge = Kind::Captcha;
            s.attempts = 2;
        });
        start_captcha(&mut kit, "M1");
        let _ = crate::upload::taken();
        let _ = testing::calls();
        send(&mut kit, "m:M1", &member("M1", &[]), "x").unwrap();
        assert!(answers(&testing::calls()).contains("1 more try"));
        send(&mut kit, "m:M1", &member("M1", &[]), "y").unwrap();
        let calls = testing::calls();
        assert!(answers(&calls).contains("out of tries"));
        assert_eq!(
            named(&calls, "messages.delete").len(),
            1,
            "the picture goes"
        );
        assert!(logged(&calls, "Out of tries"));
        assert!(kit.bot.db.pending("M1").is_none());

        let err = press(&mut kit, "v", &member("M1", &[])).unwrap_err();
        assert!(
            err.message().contains("Try again in 10 minutes"),
            "{}",
            err.message()
        );
        assert!(crate::upload::taken().is_empty());
        // After the cooldown, a new challenge.
        crate::clock::set(T0 + 10 * 60_000 + 1);
        start_captcha(&mut kit, "M1");
        assert_eq!(crate::upload::taken().len(), 1);
    }

    #[test]
    fn a_late_answer_is_refused_and_the_picture_removed() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Captcha);
        let code = start_captcha(&mut kit, "M1");
        let _ = testing::calls();
        crate::clock::set(T0 + 5 * 60_000);
        send(&mut kit, "m:M1", &member("M1", &[]), &code).unwrap();
        let calls = testing::calls();
        assert!(answers(&calls).contains("expired"));
        assert!(!gave_role(&calls, "M1"));
        assert_eq!(named(&calls, "messages.delete").len(), 1);
        // And with nothing open, the form says so.
        send(&mut kit, "m:M1", &member("M1", &[]), &code).unwrap();
        assert!(answers(&testing::calls()).contains("challenge is over"));
    }

    #[test]
    fn a_new_challenge_replaces_the_old_picture() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Captcha);
        start_captcha(&mut kit, "M1");
        let _ = testing::calls();
        start_captcha(&mut kit, "M1");
        let calls = testing::calls();
        assert_eq!(named(&calls, "messages.delete")[0].args[1], "\"PIC\"");
    }

    #[test]
    fn a_refused_upload_says_what_to_do_and_keeps_nothing() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Captcha);
        crate::upload::refuse(true);
        let err = press(&mut kit, "v", &member("M1", &[])).unwrap_err();
        assert!(err.message().contains("Another kind of challenge"));
        assert!(kit.bot.db.pending("M1").is_none());
    }

    #[test]
    fn the_picture_pick_gives_a_new_set_after_a_wrong_press() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Emoji);
        press(&mut kit, "v", &member("M1", &[])).unwrap();
        let shown = answers(&testing::calls());
        assert!(shown.contains("EPHEMERAL"));
        assert_eq!(shown.matches("p:M1:").count(), 5, "{shown}");
        let right = kit.bot.db.pending("M1").unwrap().answer;
        let wrong = crate::challenge::THINGS
            .iter()
            .map(|t| t.1)
            .find(|w| *w != right)
            .unwrap();
        press(&mut kit, &format!("p:M1:{wrong}"), &member("M1", &[])).unwrap();
        let calls = testing::calls();
        assert!(
            answers(&calls).contains("UpdateMessage"),
            "{}",
            answers(&calls)
        );
        assert!(answers(&calls).contains("2 more tries"));
        let right = kit.bot.db.pending("M1").unwrap().answer;
        // Another member's press is refused.
        assert!(press(&mut kit, &format!("p:M1:{right}"), &member("M2", &[])).is_err());
        press(&mut kit, &format!("p:M1:{right}"), &member("M1", &[])).unwrap();
        let calls = testing::calls();
        assert!(gave_role(&calls, "M1"));
        assert!(answers(&calls).contains("You're verified"));
    }

    #[test]
    fn the_question_is_asked_in_a_form() {
        let mut kit = Kit::ready(T0, |s| {
            s.challenge = Kind::Question;
            s.question = Some("What colour is the sky?".to_owned());
            s.answers = vec!["blue".to_owned()];
        });
        press(&mut kit, "v", &member("M1", &[])).unwrap();
        let shown = answers(&testing::calls());
        assert!(shown.contains("Modal") && shown.contains("What colour is the sky?"));
        send(&mut kit, "m:M1", &member("M1", &[]), "green").unwrap();
        assert!(answers(&testing::calls()).contains("2 more tries"));
        send(&mut kit, "m:M1", &member("M1", &[]), " BLUE ").unwrap();
        assert!(gave_role(&testing::calls(), "M1"));
    }

    #[test]
    fn the_other_challenge_never_uses_a_picture() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Captcha);
        kit.bot.db.save_raid(RaidState { until: T0 + 1 });
        press(&mut kit, "a", &member("M1", &[])).unwrap();
        assert!(crate::upload::taken().is_empty());
        assert_eq!(kit.bot.db.pending("M1").unwrap().kind, Kind::Emoji);
        // Under a raid the pick shows ten things.
        assert_eq!(answers(&testing::calls()).matches("p:M1:").count(), 10);

        let mut kit = Kit::ready(T0, |s| {
            s.question = Some("Q?".to_owned());
            s.answers = vec!["a".to_owned()];
        });
        press(&mut kit, "a", &member("M1", &[])).unwrap();
        assert_eq!(kit.bot.db.pending("M1").unwrap().kind, Kind::Question);
    }

    #[test]
    fn a_raid_turns_the_button_into_a_longer_picture_code_with_fewer_tries() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Button);
        kit.bot.db.save_raid(RaidState { until: T0 + 60_000 });
        let code = start_captcha(&mut kit, "M1");
        assert_eq!(code.chars().count(), 6);
        assert!(!gave_role(&testing::calls(), "M1"));
        send(&mut kit, "m:M1", &member("M1", &[]), "x").unwrap();
        assert!(answers(&testing::calls()).contains("1 more try"));
        // Once the raid is over, the button again.
        crate::clock::set(T0 + 60_001);
        press(&mut kit, "v", &member("M2", &[])).unwrap();
        assert!(gave_role(&testing::calls(), "M2"));
    }

    #[test]
    fn a_role_the_host_refuses_is_reported_to_member_and_staff() {
        let mut kit = Kit::ready(T0, |_| {});
        testing::answer(
            "community.add_role",
            Err::<(), HostError>(refused("FORBIDDEN")),
        );
        let err = press(&mut kit, "v", &member("M1", &[])).unwrap_err();
        assert!(
            err.message()
                .contains("couldn't give you the role (FORBIDDEN)")
        );
        assert!(logged(&testing::calls(), "Couldn't give the role"));
    }

    #[test]
    fn an_open_challenge_survives_a_restart() {
        let mut kit = Kit::ready(T0, |s| s.challenge = Kind::Captcha);
        let code = start_captcha(&mut kit, "M1");
        let _ = testing::calls();
        kit.restart();
        send(&mut kit, "m:M1", &member("M1", &[]), &code).unwrap();
        let calls = testing::calls();
        assert!(gave_role(&calls, "M1"));
        assert_eq!(named(&calls, "messages.delete").len(), 1);
    }
}
