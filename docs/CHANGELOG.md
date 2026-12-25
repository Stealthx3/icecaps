# Changelog

All notable changes to IceCaps. The format follows Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Added

- The repository: plan, decision log, vendored standards, devkit 1.2.0 pin, licence.
- The shared EDID parity vectors (`parity/`, set version 1) with expected answers from an
  independent reference decoder, and the runner that checks AudioCaps 1.1.3 and DisplayCaps 1.0.0
  against them.
- Set version 1.1: seven synthetic vectors (HDMI latency, truncated CTA block, missing extension,
  too short, bad header), and the accepted edid-decode differences with their reasons.
