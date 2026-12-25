import QtQuick
import QtQuick.Layouts

// Signs in to the platform of a channel, or takes its stream key (ACC-01).
ColumnLayout {
    id: root

    required property string platform
    // Whether the channel uses the account, instead of a stream key.
    required property bool usesAccount
    // Whether the settings on this page were saved like that.
    required property bool isSaved
    readonly property var account: Backend.accounts.find(account => account.platform === platform) ?? {
        platform: platform,
        label: "",
        account: null,
        isReady: false,
        clientId: null,
        needsSecret: true,
        isSigningIn: false,
        address: null,
        code: null
    }
    readonly property bool isSignedIn: account.account !== null
    property bool showApp: false

    signal chosen(bool usesAccount)

    function signIn(): void {
        chosen(true);
        Backend.run("signIn", {
            platform: platform
        });
    }

    spacing: 8

    GridLayout {
        Layout.fillWidth: true
        columns: root.width < Theme.size(600) ? 1 : 2
        columnSpacing: 8
        rowSpacing: 4

        Caption {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: {
                if (!root.usesAccount && !root.account.isReady && !root.isSignedIn) {
                    return "This version cannot sign in to " + root.account.label + " yet.";
                }
                if (!root.usesAccount) {
                    return "This channel uses a stream key.";
                }
                if (root.account.isSigningIn) {
                    return root.account.code ? "Enter this code in your browser: " + root.account.code : "Sign in with your browser. This page goes on by itself.";
                }
                if (!root.isSignedIn) {
                    return "Not signed in.";
                }
                return "Signed in as " + root.account.account + "." + (root.isSaved ? "" : " Press Save to use it for this channel.");
            }
            quiet: !root.account.isSigningIn
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 8

            TextButton {
                visible: root.account.isSigningIn && root.account.address !== null
                text: "Open the browser again"
                onClicked: Qt.openUrlExternally(root.account.address)
            }

            TextButton {
                visible: root.account.isSigningIn
                text: "Cancel"
                onClicked: Backend.run("cancelSignIn")
            }

            TextButton {
                visible: root.account.isReady && !root.account.isSigningIn && !(root.usesAccount && root.isSignedIn) || !root.usesAccount && root.isSignedIn
                text: root.isSignedIn ? "Use " + root.account.account : "Sign in to " + root.account.label
                colour: Theme.accent
                onClicked: {
                    if (root.isSignedIn) {
                        root.chosen(true);
                    } else {
                        root.signIn();
                    }
                }
            }

            TextButton {
                visible: root.usesAccount && root.isSignedIn
                text: "Sign out"
                onClicked: Backend.run("signOut", {
                    platform: root.platform
                })
            }

            TextButton {
                visible: root.usesAccount && !root.account.isSigningIn
                text: "Use a stream key"
                onClicked: root.chosen(false)
            }

            IconButton {
                iconName: "settings"
                help: "Use your own app of " + root.account.label
                onClicked: root.showApp = !root.showApp
            }
        }
    }

    RowLayout {
        visible: root.showApp
        spacing: 8

        Caption {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            quiet: true
            text: (root.account.isReady ? "" : "This version has no app registered at " + root.account.label + " yet. ") + "Enter an app that you registered there."
        }

        TextButton {
            text: "Show me how"
            onClicked: Qt.openUrlExternally("https://github.com/" + Backend.repository + "/blob/main/docs/platforms.md")
        }
    }

    RowLayout {
        Layout.fillWidth: true
        visible: root.showApp
        spacing: 8

        Field {
            id: clientId

            Layout.fillWidth: true
            Layout.preferredWidth: 1
            text: root.account.clientId ?? ""
            placeholderText: "Client ID"
            Accessible.name: placeholderText
        }

        Field {
            id: clientSecret

            Layout.fillWidth: true
            Layout.preferredWidth: 1
            visible: root.account.needsSecret
            echoMode: TextInput.Password
            placeholderText: root.account.clientId ? "Saved. Type here to replace it." : "Client secret"
            Accessible.name: "Client secret"
        }

        TextButton {
            text: "Use this app"
            // The saved secret belongs to the saved ID.
            enabled: !root.account.needsSecret || (clientId.text === "") === (clientSecret.text === "")
            onClicked: {
                Backend.run("setClient", {
                    platform: root.platform,
                    id: clientId.text,
                    secret: clientSecret.text
                });
                clientSecret.clear();
                root.showApp = false;
                if (clientId.text !== "") {
                    root.signIn();
                }
            }
        }
    }
}
