# Governance

| Role | Can do | Who |
| --- | --- | --- |
| Contributor | Open issues and pull requests from a fork | Everyone |
| Triager | Label, assign and close issues | Contributors invited after helping regularly |
| Platform maintainer | Review and merge changes to one platform | Contributors invited after several merged pull requests for it |
| Lead maintainer | Everything, including releases | [@izanmaizan](https://github.com/izanmaizan) |

The lead maintainer sends the invitations. You can also ask for a role in Discussions, with links to your work.

Decisions are made in issues, in public. When people disagree and the discussion stalls, the lead maintainer decides and writes down why.

Someone inactive for a year moves back to contributor and can return by asking.

## Releases

Versions follow [Semantic Versioning](https://semver.org). To release:

1. Move the Unreleased entries in `CHANGELOG.md` under the new version and set the same version in `Cargo.toml`.
2. Merge that through a pull request.
3. Push the tag, for example `v0.2.0`. The release workflow builds every platform and publishes the files with checksums.
