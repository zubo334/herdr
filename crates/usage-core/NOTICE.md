# CodexBar provider port

The provider contract, credential discovery rules, direct HTTP strategies, and
quota normalization in this crate are adapted from:

- https://github.com/steipete/CodexBar
- Source commit: 7447bc77c2497323d9c41e40164ce705533493c8
- Copyright (c) 2026 Peter Steinberger
- License: MIT (the complete notice is in LICENSE-CodexBar)

Reference paths:

- Sources/CodexBarCore/Providers/ProviderFetchPlan.swift
- Sources/CodexBarCore/UsageFetcher.swift
- Sources/CodexBarCore/Providers/Codex/CodexOAuth/
- Sources/CodexBarCore/Providers/Codex/CodexProviderDescriptor.swift
- Sources/CodexBarCore/Providers/Codex/CodexRateWindowNormalizer.swift
- Sources/CodexBarCore/Providers/Claude/ClaudeOAuth/
- Sources/CodexBarCore/Providers/Claude/ClaudeConfigPaths.swift
- Sources/CodexBarCore/Resources/Plugins/zai.js
- Sources/CodexBarCore/Providers/Zai/ZaiSettingsReader.swift
- Sources/CodexBarCore/Providers/Antigravity/AntigravityQuotaSummaryParser.swift
- Sources/CodexBarCore/Providers/Antigravity/AntigravityStatusProbe.swift

The OpenCode Go provider follows source commit
785de55b56d4855d747ea06c5257d589a7b2d4ed:

- Sources/CodexBarCore/Providers/OpenCodeGo/OpenCodeGoUsageFetcher.swift
- Sources/CodexBarCore/Providers/OpenCodeGo/OpenCodeGoLocalUsageReader.swift (CLI credential lookup)
- Sources/CodexBarCore/Providers/OpenCodeGo/OpenCodeGoSettingsReader.swift

The Vercel Token Pass provider follows source commit
4fe80b9893462a85ea3a472f76afdcba2d913a27:

- Sources/CodexBarCore/Resources/Plugins/vercel.js (Token Pass section)

This port implements direct OAuth/API quota collection. Antigravity has no
readable shared credential, so its quotas come from the non-interactive
`agy usage --json` report, which keeps login and token refresh inside agy.
OpenCode Go reads opencode's stored login from its SQLite database read-only,
and Vercel Token Pass reads the AI Gateway key from opencode's config the same way.
Browser automation, interactive CLI/PTY probes, account switching, and local
cost-log scanning are not part of its collection path. Shared Codex and Claude
CLI credentials remain read-only, matching the reference's native credential
ownership policy.

Herdr-specific integration is licensed under the repository's Apache-2.0 license.
