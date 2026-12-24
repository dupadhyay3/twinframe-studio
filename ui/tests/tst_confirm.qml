pragma ComponentBehavior: Bound

import QtQuick
import QtTest
import ".."

// A question must do what it asks about, although its page goes away.
TestCase {
    id: test

    property int confirmed: 0

    function button(parent: Item, text: string): Item {
        if (parent instanceof TextButton && (parent as TextButton).text === text) {
            return parent;
        }
        for (const child of parent.children) {
            const found = button(child, text);
            if (found) {
                return found;
            }
        }
        return null;
    }

    function press(text: string): void {
        confirmed = 0;
        page.active = true;
        const found = button(page.item, text);
        verify(found, text);
        mouseClick(found);
        verify(!page.active);
    }

    function test_answers(): void {
        press("End stream");
        compare(confirmed, 1);
        press("Cancel");
        compare(confirmed, 0);
    }

    name: "Confirm"
    when: windowShown
    width: 800
    height: 600
    visible: true

    Loader {
        id: page

        anchors.fill: parent
        active: false
        sourceComponent: ConfirmPage {
            title: "End the stream?"
            question: "Your viewers will see it."
            action: "End stream"
            onClosed: page.active = false
            onConfirmed: test.confirmed += 1
        }
    }
}
