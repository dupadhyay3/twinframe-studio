# Warnings on Windows, and signing the installer

Windows, Edge and Chrome warn about the installer because it is new and not signed. It does not mean that they found a virus. The publisher in the properties of the file and in the list of installed apps is only text. Windows does not trust it, so the window before the installation says "Unknown publisher" until the installer has a certificate.

Checked in December 2026. Look at the prices again before you buy anything.

## What helps

| Way | Cost | Publisher that Windows shows | Warnings |
|---|---|---|---|
| Microsoft Store, as an MSIX package | Free, also for one person | The name of the developer account | None |
| [SignPath Foundation](https://signpath.org/), for open-source projects that it accepts | Free | "SignPath Foundation" | Fewer with time |
| Certum Open Source certificate in the cloud, for one person | About 49 euros plus tax | "Open Source Developer" and the legal name | Fewer with time |
| Normal certificate (OV), from any provider | About 150 to 300 dollars a year | The legal name of the person or company | Fewer with time |
| Certificate with extended validation (EV) | From about 400 dollars a year | The legal name of the company | The same as OV since 2024 |
| Azure Artifact Signing | About 10 dollars a month | The legal name | One person can only get it in the USA and Canada |
| A certificate that you make yourself | Free | None | The same as without one |

- **No certificate removes the warning at once.** [Microsoft says](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) that trust grows with downloads, over several weeks and hundreds of installations. With a certificate, the next version keeps that trust. Without one, each version starts again from zero.
- **A nickname cannot be the signed publisher.** The provider checks an identity document and puts that name into the certificate. A company has its own name there.
- **The Store** needs a second kind of package. The virtual camera, which other programs load, and plugins would have to be tested there, and may not work. An installer like the present one can also be in the Store, but needs a certificate.
- **SignPath** accepts only public projects without closed parts. The team that owns the repository has to apply, use two-factor authentication, and name SignPath on the website of the project. It decides whom it accepts. It checks where a build comes from with its own step in GitHub Actions, so the script below may need a change.

## If it says that there is a virus

A warning with the name of a virus, such as "Trojan", is a mistake that Microsoft can correct for free. Send the installer at [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/wdsi/filesubmission) as a software developer, and choose that it was detected by mistake. This does not remove the warning about an unknown app.

For Chrome, use [the form of Google](https://safebrowsing.google.com/safebrowsing/report_error/) if it calls the page or the file dangerous.

## Turn signing on

The build is ready for a certificate. Add these under **Settings, Secrets and variables, Actions** of the repository. Only its owner can do that.

| Secret | Certum in the cloud | SSL.com eSigner |
|---|---|---|
| `TWINFRAME_SIGN_STORE` | `CERTUMCLOUD` | `ESIGNER` |
| `TWINFRAME_SIGN_PASSWORD` | the email and the `secret` of the `otpauth://` link, as `email\|secret` | the user name and password, as `name\|password` |
| `TWINFRAME_SIGN_KEY_PASSWORD` | leave out | the secret for one-time passwords (TOTP) |
| `TWINFRAME_SIGN_ALIAS` | the name in the certificate | the ID of the credential |
| `TWINFRAME_SIGN_KEYSTORE` | the number of the card, only if there is more than one | leave out |

Other services have other values: see [Jsign](https://github.com/ebourg/jsign), which `scripts/sign-windows.sh` uses. Then start **Build** by hand under **Actions** to try it. A tag for a release signs its installers as well. Other builds stay unsigned, because some services allow only a few signatures.

The app, its Qt part, the installer and the uninstaller get a signature. The files of OBS Studio in the package do not.

This was tested on Linux with a certificate made for the test, and not yet with a real one or on Windows.
