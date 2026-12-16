use crate::api::{self, ApiError};
use crate::entropy::query_seed;
use crate::model::{Transfer, format_bytes, should_refetch};
use homns::{Client, Meta};
use std::rc::Rc;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

struct Session {
    meta: Meta,
    client: Client,
}

#[derive(Clone, PartialEq)]
struct Outcome {
    title: String,
    text: String,
    transfer: Transfer,
    client_ms: f64,
}

fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now())
}

fn describe<E: std::fmt::Display>(stage: &'static str) -> impl FnOnce(E) -> String {
    move |error| format!("{stage}: {error}")
}

async fn open_session() -> Result<Session, String> {
    let meta = api::fetch_meta().await.map_err(describe("meta"))?;
    let params = meta.params().map_err(describe("parameters"))?;
    let a_seed = meta
        .a_seed_bytes()
        .ok_or_else(|| "meta: malformed a_seed".to_string())?;
    let hint = api::fetch_hint(&meta.digest)
        .await
        .map_err(describe("hint"))?;
    let client = Client::new(params, a_seed, &hint).map_err(describe("hint"))?;
    Ok(Session { meta, client })
}

enum Attempt {
    Done(Outcome),
    Stale,
}

async fn attempt(session: &Session, index: usize, retried: bool) -> Result<Attempt, String> {
    let title = session
        .meta
        .records
        .get(index)
        .cloned()
        .ok_or_else(|| "record no longer available".to_string())?;
    let seed = query_seed().map_err(|e| format!("entropy: {e:?}"))?;
    let started = now_ms();
    let query = session
        .client
        .query(index, seed)
        .map_err(describe("query"))?;
    let prepared = now_ms();
    let answer = match api::post_query(&session.meta.digest, query).await {
        Ok(answer) => answer,
        Err(ApiError::Status(status)) if should_refetch(status, retried) => {
            return Ok(Attempt::Stale);
        }
        Err(error) => return Err(describe("query")(error)),
    };
    let received = now_ms();
    let bytes = session
        .client
        .recover(seed, &answer)
        .map_err(describe("recover"))?;
    let finished = now_ms();
    let params = session.meta.params().map_err(describe("parameters"))?;
    Ok(Attempt::Done(Outcome {
        title,
        text: String::from_utf8_lossy(&bytes).into_owned(),
        transfer: Transfer::of(&params),
        client_ms: (prepared - started) + (finished - received),
    }))
}

async fn retrieve(
    session: Rc<Session>,
    index: usize,
    install: impl Fn(Rc<Session>),
) -> Result<Outcome, String> {
    match attempt(&session, index, false).await? {
        Attempt::Done(outcome) => Ok(outcome),
        Attempt::Stale => {
            let fresh = Rc::new(open_session().await?);
            install(fresh.clone());
            match attempt(&fresh, index, true).await? {
                Attempt::Done(outcome) => Ok(outcome),
                Attempt::Stale => Err("query: digest changed again".to_string()),
            }
        }
    }
}

#[function_component(App)]
pub fn app() -> Html {
    let session = use_state(|| None::<Rc<Session>>);
    let error = use_state(|| None::<String>);
    let outcome = use_state(|| None::<Outcome>);
    let busy = use_state(|| false);

    {
        let session = session.clone();
        let error = error.clone();
        use_effect_with((), move |_| {
            spawn_local(async move {
                match open_session().await {
                    Ok(opened) => session.set(Some(Rc::new(opened))),
                    Err(message) => error.set(Some(message)),
                }
            });
            || ()
        });
    }

    let on_pick = {
        let session = session.clone();
        let error = error.clone();
        let outcome = outcome.clone();
        let busy = busy.clone();
        Callback::from(move |index: usize| {
            let Some(current) = (*session).clone() else {
                return;
            };
            let session = session.clone();
            let error = error.clone();
            let outcome = outcome.clone();
            let busy = busy.clone();
            busy.set(true);
            error.set(None);
            spawn_local(async move {
                let install = {
                    let session = session.clone();
                    move |next: Rc<Session>| session.set(Some(next))
                };
                match retrieve(current, index, install).await {
                    Ok(result) => outcome.set(Some(result)),
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };

    let status = match (&*session, &*error) {
        (_, Some(message)) => html! { <p class="error" role="alert">{ message.clone() }</p> },
        (None, None) => html! { <p class="status">{ "Loading parameters and hint..." }</p> },
        (Some(_), None) if *busy => html! { <p class="status">{ "Retrieving privately..." }</p> },
        (Some(_), None) => html! {},
    };

    let picker = match &*session {
        Some(ready) => {
            let count = ready.meta.records.len();
            let buttons = ready.meta.records.iter().enumerate().map(|(index, title)| {
                let on_pick = on_pick.clone();
                let onclick = Callback::from(move |_| on_pick.emit(index));
                html! {
                    <li>
                        <button type="button" {onclick} disabled={*busy}>{ title.clone() }</button>
                    </li>
                }
            });
            html! {
                <>
                    <p class="copy">
                        { format!("Pick a record. The page encrypts the choice as LWE ciphertexts, the origin computes over every record, and only this page can decode the reply. The origin learns that a retrieval happened, not which of the {count} records was read.") }
                    </p>
                    <ul class="records">{ for buttons }</ul>
                </>
            }
        }
        None => html! {},
    };

    let result = match &*outcome {
        Some(found) => html! {
            <section class="result">
                <h2>{ found.title.clone() }</h2>
                <pre>{ found.text.clone() }</pre>
                <table class="stats">
                    <tbody>
                        <tr><th scope="row">{ "hint" }</th><td>{ format_bytes(found.transfer.hint) }</td></tr>
                        <tr><th scope="row">{ "query upload" }</th><td>{ format_bytes(found.transfer.query) }</td></tr>
                        <tr><th scope="row">{ "answer download" }</th><td>{ format_bytes(found.transfer.answer) }</td></tr>
                        <tr><th scope="row">{ "client time" }</th><td>{ format!("{:.0} ms", found.client_ms) }</td></tr>
                    </tbody>
                </table>
            </section>
        },
        None => html! {},
    };

    html! {
        <main>
            <h1>{ "Private post retrieval" }</h1>
            { picker }
            { status }
            { result }
        </main>
    }
}
