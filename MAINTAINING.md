# Maintaining the plugin SDK

The SDK maintainer owns the documented behavior, compatibility tests and examples. Host maintainers supply the released interface and fix differences reported through that interface. Plugin authors should be able to report and reproduce an issue without source access to the host.

## Prepare a change

1. Record the host build, SDK tag, example input, expected response, actual response and refusal code. Use synthetic data. Reproduce the failure in a contract test before changing the interface.
2. Preserve existing names and meanings. If a host cannot enforce a new capability, require an explicit refusal such as `needs_newer_core`. Remove a private implementation only after proving that the public behavior and older examples survive.
3. Keep domain decisions in the plugin. For a generalization, show two plugins expressing the behavior through different declarations. Count the host cases removed and include validation and schema code in the size comparison.
4. Have the host maintainer provide the versioned interface from a released build. Generate the command catalog with [commands/write.py](commands/write.py) against that exact executable. The [frame exporter](tools/frame-offer.sh) belongs to host maintenance. It exports only the names available to a screen. Plugin authors need neither exporter.
5. Keep [compatibility fixtures](tools/frozen/README.md) append-only. Add a dated set after the supporting host ships. Preserve prior samples, checksums and expected outcomes.

## Check a release

Run from the SDK root with Python 3, the Rust toolchain and the matching released host on the path.

```sh
bash tests.sh
python3 commands/write.py --ds "$(command -v ds)" --check
```

A catalog difference calls for review against the named host version. Never replace the reference automatically to turn a failure green. The [version table](README.md#using-it) records which build generated each catalog.

- Build [Echo](DEVELOPERS.md#build-and-check) with private repositories and their caches unavailable. Run the same WebAssembly file on each supported test host. Verify the successful call, refusal and removal separately.
- Review [plugin trust](TRUST.md) for the exact host and package. Keep test results, host versions, package digest, signer, permissions, reviewer and any unresolved refusals with the release record.
- For a public release, check the intended files, history and license. Verify the release URL and dependency tag without credentials. Test from a developer environment with only the SDK and third-party dependencies available.
- Publish an immutable `contract-vX.Y.Z` tag after review. Record the host version and command catalog build in the README. Never move a published tag. The running documentation can advance independently of a tagged dependency.

## What may be published

Publish an approved SDK tree with a release identity. The first public release starts a fresh history. Later releases descend only from the previous public release. Include the SDK crates, interface documentation, host command snapshot, examples, build checks, licenses and synthetic compatibility fixtures. Keep implementation repositories, installed customer or product manifests, named people, private history and signing material out. Generate the public checksum list from the included fixtures. Retain the complete compatibility suite internally.

Before announcing a release, compare the published tree with the reviewed file list and verify both the branch and immutable tag from an anonymous connection. External contributions require independent review. A change to the SDK cannot by itself grant access to any device or project.

## Current limits

The SDK build and an authorized host installation are separate checks. The current preview pairs the 1.4.547 interface with a 1.4.546 catalog. The frozen call and answer samples come from 1.4.528. Version-to-version execution needs separate host evidence. The [open installation issue](README.md#acceptance-test) remains unresolved. The catalog is a versioned snapshot. It cannot establish which rights the running host will grant.
