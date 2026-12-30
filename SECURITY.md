# Security policy

## Supported versions

Zalix is before 1.0. Security fixes go into the `main` branch and the latest version.

## Reporting a vulnerability

Please **do not open a public issue** for a security problem. Open the
[Security tab](https://github.com/samt-qa/Zalix/security) of this repository and choose **Report a
vulnerability**. Please include what it allows, the steps that show it, and your versions of Zalix
and Windows.

## Of particular interest

Zalix moves folders and deletes registry keys, often as administrator, so these matter most:

- moving or deleting anything that [the safety rules](docs/SAFETY.md) protect,
- following a link or junction out of the intended folder,
- running something other than the uninstaller a program registered,
- a cleanup that cannot be undone.

## Known limitation

The quarantine is in the user's own profile, so any program running as that user can alter it. An
altered session restored as administrator could write where that program could not. Until this is
fixed, restore as administrator only on a computer you trust.
