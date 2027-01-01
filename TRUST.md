# Plugin trust and release criteria

**Status — proposed release requirements.** The SDK describes a contract. This document does not certify that any deployed host enforces every requirement below. Until that evidence exists, keep external packages away from customer projects.

## What the kit documents today

The [plugin catalog](commands/plugin.json) accepts a local file, an HTTPS address, a browser-selected file or a catalog ID. The expected digest is optional on installation. The catalog describes manifest checks, certified files for automatic renewal, and consent for certain outbound requests. None of these descriptions proves that the host enforces the proposed signer policy. A digest lets the host compare bytes with an expected value. A signature can identify the publisher of those bytes. The host still has to decide whether that publisher may supply this plugin and which actions this caller may perform.

The command snapshot is from build `2026.12.25.002234`. On empty offline devices, builds `2026.12.29.104517` and `2026.12.31.150909` refused local installation with `right_missing` for `plugin.file` / `write`. The catalog reports authority `none` without documenting the local-file requirement. The [manifest checker](core/door/manifest/src/check.rs) reserves host-wide refusals such as [right_missing](commands/refusals.json) to the host. That trial establishes a denied installation only. It provides no evidence of signature enforcement, runtime containment or access to a real project.

The catalog also lists auxiliary program downloads and automatic renewal. It does not establish signer verification, fresh approval after a permission change, or disabling a previously installed file when it is withdrawn. Public visibility controls discovery. It does not establish approval.

## Proposed distribution policy

A managed installation is one controlled by a deployment administrator. The publisher identifies the package. A reviewer approves its digest and permissions. The administrator selects channels and devices. The person decides whether to grant the requested consent. The host must enforce all of these decisions. The SDK preview supports building and testing. It does not offer the development session proposed below.

| Publisher and evidence | Where the package may run | Required decision |
| --- | --- | --- |
| Data Solutions release signed by an approved release identity | Approved channel and compatible host | Verify the exact package, publisher, namespace, release and channel. Apply the same runtime restrictions to company code. |
| Third-party publisher with its own verified identity | Isolated development device first | Require a separate review and deployment approval for that exact digest and requested capabilities before a managed installation. Preserve the original publisher's identity. |
| Local unsigned development build | Explicit development session with synthetic data only | Disable customer credentials, shared projects, network access and automatic updates. Discard the session afterward. |
| Unknown publisher, mismatched package, revoked release or invalid signature | Nowhere in managed installations | Refuse before loading any code or screen. Record the reason. |

The company controls its own release keys. An external developer signs with their own identity. Approval records a reviewed package and permission set separately. A developer must never need a company key.

## Proposed host requirements

- **Before loading** verify the signed package index and all included bytes, including the manifest, module, views, scripts, assets and auxiliary programs. Bind the publisher to the allowed plugin ID and namespace. Reject invalid formats, duplicate paths, incompatible versions and unexpected executable content. Use a maintained verification library and explicit identity policy.
- **On every call** grant only the intersection of declared capabilities, deployment policy, project membership, the caller's current rights and any required consent. Scope reads and changes to the intended project and object. Recheck delegated calls and returned actions under the original caller. Only the host may authorize and commit changes.
- **At runtime** use an isolated module with a minimal host interface. Default to no filesystem, process, credential or network access. Bound memory, time, result size and follow-up work. Refuse external packages declaring native programs or executable screens until their separate isolation is verified.
- **At the interface** treat labels, metadata, imported content, replies, tutorials and tool instructions as untrusted data. Render text safely. Allow only declared, validated host actions. Keep permission prompts in trusted host UI and show the publisher, project, requested action and destination.
- **During updates** recheck identity, digest, approved version and permissions. A new signer, broader rights or new destination requires fresh approval. Apply revocations, reject unauthorized downgrades and define how long offline approval stays valid. A refused update must preserve project data. Disable a revoked version even if it was previously installed.

## Evidence required before opening distribution

These are acceptance criteria. None of the seven scenarios has a recorded end-to-end pass in this preview. Use an isolated test host with synthetic projects. Keep a decision log without secrets or project content. For each test record the package digest, signer, version, requested scope, decision, reason and observed side effects.

| Check | Required outcome |
| --- | --- |
| Approved Echo, permitted user | Install, return `hello`, refuse empty input, remove with confirmation. |
| Unapproved package, altered bytes or wrong publisher | Refuse before any code or UI runs. |
| Approved package, user lacking the requested project right | Refuse the action with no project changes, including when another command requests it. |
| Missing consent, withdrawn consent or changed destination | No outbound transfer. |
| Untrusted text or invalid action in a reply | Display inert text or refuse the reply. No implicit commands or approval prompts from the plugin. |
| Exceeded resource budget | Stop that call, retain a usable host and leave no partial write. |
| Revoked release, stale approval or expanded permissions | Block activation until an approved version and permission decision are available. |

Design references include [Sigstore identity verification](https://docs.sigstore.dev/cosign/verifying/verify/), [WebAssembly capability isolation](https://docs.wasmtime.dev/security.html) and [The Update Framework's update protections](https://theupdateframework.io/docs/security/). These are guidance for the proposed policy.
