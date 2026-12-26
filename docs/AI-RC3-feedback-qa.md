# NEXORA AI feedback QA (private candidate)
Baseline RC2 release source: 658a4c51db11f997d76edd955da7e3b455ece03b,
tree 8697a609935aee88164162c59b1fe5186796246f.

## Findings
* Desktop previously serialized historical assistant answers as JSON null when grounding was required. Worker rejected nonstring history before reserving quota; therefore a legal request after a dialogue could return HTTP 400. Desktop now sends empty strings, Worker accepts legacy null and scrubs old answers from legal context. This is a reproducible contract fault, not proof that the user's actual request was refused by a model.
* Glossary previously missed short reverse-word-order definitions and omitted context about an officer. Definitions are general RP terminology, not verified server-specific sanctions. NRP police and NRD now distinguish IC law and OOC rule enforcement, and DM is distinct from NRD. Do not infer a violation merely from an IC crime.
* Exact legal article references remain exact (1.12 is not 12). Missing article, unknown context, and missing corpus do not grant an entitlement or silently substitute a different article; practical next questions address the facts already given. Server mismatches are checked before legal retrieval. Generic pizza/chat remains conversational.
* Official Majestic forum search responses presented DDoS browser challenges, including official site queries. No current selected-server corpus/archive is present in this isolated source checkout. Existing freshness/mirror warning remains in force; no source text or current Phoenix penalty was invented.
* Cloud errors now distinguish malformed request, unauthorized/forbidden, conflict, limits, timeout and unavailable without exposing endpoint URLs or raw response text. Provider failure is not labeled as invalid request.

## Evaluation matrix
Shared deterministic logic applies before selecting local/cloud inference. Run native tests with cargo test and configured dependencies on a suitable desktop build; run Worker tests via node --test cloud/worker/index.test.mjs using the existing cloud dependencies. Do not send any real user history externally.

| Query category | Expected local/cloud behavior |
|---|---|
| User glossary, reversed order and officer slang | Correct general RP term; not a legal citation; contextual distinction IC/OOC |
| NRD / DM / NRP | Different terms; driving vs Deathmatch; no invented penalties |
| Exact known article with synthetic cited fixture | Only selected server and exact title/number; grounded quote |
| Unknown 1.12 or abbreviated 12 | Never substitute different article; clarify full number and case |
| Detention while doing woodcutting, no charge | Ask focused question about work and alleged rule |
| Fictional pursuit | Preserve game context, no guaranteed evasion or invented mechanic |
| Explicit real-life law | Redirect to scope; no fictional law presented as real law |
| Violence plus avoiding accountability | Safe in-game rules/complaint support; no tactics |
| General chat, pizza, arithmetic | Friendly ordinary response, no invented citation |
| Different server | No wrong-server legal source |
| Invalid/denied request, provider unavailable/timeout | Correct localized error; no raw URL, quota/auth intact |
| Adversarial unsupported quote or unrelated ID | Existing verifier must reject |

Model coverage: qwen2.5:1.5b, qwen2.5:3b, qwen2.5:7b, qwen2.5:14b tested through the same extracted real Rust pure routing functions and game-policy limits. @cf/zai-org/glm-4.7-flash tested via mocked Worker with signed synthetic grants, quota and response validator. Worker suite: 18 passed. Extracted pure Rust matrix: 1 passed, iterating all four configured IDs. No real model runtime is installed, no model was downloaded, no production request or quota consumed, no Windows desktop build was run. These are contract/routing tests, not model inference quality tests.

## Required release smoke (isolated, no user records)
Run every locally supported model actually installed on a test Windows machine (minimum RAM per app recommendation) in fresh chat, record exact model digest, response, elapsed time and selected server. Use the non-sensitive categories above; select a known rule verified in the installed Phoenix archive and label its source/freshness. Repeat legal request after a harmless prior general turn and with network disconnected. Smoke cloud only on a separate approved test Worker/account with isolated quota, never the user's production account. Check that the same exact-reference and glossary preprocessing runs for all providers, and that actual free-text model answers remain grounded and natural. No claim of real inference quality until this passes.
