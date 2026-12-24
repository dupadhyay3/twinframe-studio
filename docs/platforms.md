# Register TwinFrame Studio at the platforms

**Not needed now.** The app works fully with stream keys and with the WHIP address of Restream. These steps are for later, when signing in should work too.

Signing in with the browser needs an app that is registered at each platform. The owner of a build does this once and puts the values into the build. Without them the app hides the sign-in buttons, and everyone can use a stream key, or enter an app of their own under **Settings, Where to stream**.

Nothing here has been tried with real accounts yet. The sign-in is tested against a stand-in for the platforms. The names of buttons may differ a little from what the websites show today.

All apps use the same redirect address. Copy it exactly:

```
http://localhost:47813/callback
```

## Google (YouTube)

1. Open [console.cloud.google.com](https://console.cloud.google.com/) and create a project, for example "TwinFrame Studio".
2. Under **APIs & Services, Library**, find **YouTube Data API v3** and enable it.
3. Under **Google Auth Platform**, fill in **Branding**: the name of the app, an email for support and one for contact.
4. Under **Audience**, choose **External**, and add the Google account of each tester as a **test user**.
5. Under **Data Access**, add the scope `https://www.googleapis.com/auth/youtube`.
6. Under **Clients**, create a client of the type **Desktop app**. It accepts the redirect address without entering it.
7. Keep the **client ID** and the **client secret**.

While the app is in testing, only the test users can sign in, up to 100, and Google signs them out after 7 days. For everyone else, publish the app under **Audience** and send it for verification. Google then asks for a website with a privacy policy and for a video of the app. Until it is verified, users see a warning.

The channel also needs live streaming turned on at [youtube.com/features](https://www.youtube.com/features). The first time takes up to 24 hours. Each project has a daily limit of requests to YouTube; ask Google for more before many people use the app.

## Twitch

1. Turn on two-factor authentication for the Twitch account.
2. Open [dev.twitch.tv/console/apps](https://dev.twitch.tv/console/apps) and choose **Register Your Application**.
3. Enter a name. It must be unique and must not contain "Twitch".
4. Add the redirect address above. The app does not use it, but Twitch asks for one.
5. Choose the category **Broadcaster Suite** and the client type **Public**. The type cannot be changed later.
6. Keep the **client ID**. A public app has no secret.

The app asks for `channel:read:stream_key` and `channel:manage:broadcast`.

## Kick

1. Turn on two-factor authentication for the Kick account.
2. Open [kick.com/settings/developer](https://kick.com/settings/developer) and create an app.
3. Add the redirect address above.
4. Choose these permissions: `user:read`, `channel:read`, `channel:write` and `streamkey:read`. Leave webhooks off.
5. Keep the **client ID** and the **client secret**.

## Restream

1. Open [developers.restream.io](https://developers.restream.io/), sign in and create an application.
2. Add the redirect address above.
3. Choose the scopes `profile.read`, `stream.read`, `channel.read` and `channel.write`.
4. Keep the **client ID** and the **client secret**.

WHIP needs no app: add **Restream**, change it to **Restream WHIP** in the list beside its name, and paste the WHIP address of your Restream account. It holds your key, so treat it like a password.

## Meta (Facebook and Instagram)

Nothing to enter in the app yet. It opens Live Producer of Facebook or Instagram, where you copy the stream key and set the title. To prepare Facebook in the app later:

1. Open [developers.facebook.com](https://developers.facebook.com/) and create an app for a business, connected to a business portfolio.
2. Complete the verification of the business.
3. Ask for the **Live Video API** feature and, for your own profile, the permission `publish_video`; for pages, `pages_manage_posts` and `pages_read_engagement`. Meta reviews this and wants a video of the working app.

Instagram has no public interface for going live from another app.

## Put the values into the builds

In this repository on GitHub, open **Settings, Secrets and variables, Actions**, and add these secrets. Never put them into a file.

| Secret | Value |
|---|---|
| `TWINFRAME_GOOGLE_CLIENT_ID` | Client ID from Google |
| `TWINFRAME_GOOGLE_CLIENT_SECRET` | Client secret from Google |
| `TWINFRAME_TWITCH_CLIENT_ID` | Client ID from Twitch |
| `TWINFRAME_KICK_CLIENT_ID` | Client ID from Kick |
| `TWINFRAME_KICK_CLIENT_SECRET` | Client secret from Kick |
| `TWINFRAME_RESTREAM_CLIENT_ID` | Client ID from Restream |
| `TWINFRAME_RESTREAM_CLIENT_SECRET` | Client secret from Restream |

The next build contains them. For a build on your own computer, set environment variables with the same names before `scripts/build-app.sh`.

Anyone can read these values out of an installed app. They identify the app and give no access to an account or a channel. Google says so for desktop apps. Kick and Restream do not, so ask them before a public release, or leave their secrets out: users can then enter an app of their own.
