pragma Singleton

import QtQuick

// The menus of the right mouse button, for `Backend.openMenu`.
QtObject {
    id: root

    function send(name: string, values: var): var {
        return () => Backend.run(name, values);
    }

    // For the selected source or group. `rename` is null where there is no name.
    function item(rename: var): var {
        const item = Backend.selected;
        if (!item) {
            return [];
        }
        const entry = Backend.items.find(other => other.id === item.id);
        const id = {
            item: item.id
        };
        const order = to => send("reorder", Object.assign({
                to: to
            }, id));
        const turn = degrees => send("setRotation", Object.assign({
                degrees: item.rotation + degrees
            }, id));
        const flip = side => {
            const flipped = Object.assign({}, item.flip);
            flipped[side] = !flipped[side];
            return send("setFlip", Object.assign({
                flip: flipped
            }, id));
        };
        const single = !item.isGroup;
        const free = !item.locked;
        const about = Backend.about?.source === item.source ? Backend.about : null;
        const other = Backend.layout === "horizontal" ? "vertical" : "horizontal";
        return [
            {
                text: "Show",
                checked: entry?.visible ?? true,
                run: send("setVisible", Object.assign({
                    on: !(entry?.visible ?? true)
                }, id))
            },
            {
                text: "Lock its place",
                checked: item.locked,
                run: send("setLocked", Object.assign({
                    on: free
                }, id))
            },
            ...(rename ? [
                    {
                        text: "Rename",
                        run: rename
                    }
                ] : []), null,
            {
                text: "Place",
                rows: [
                    {
                        text: "Fill the picture",
                        enabled: free,
                        run: send("fill", id)
                    },
                    {
                        text: "Fit in the picture",
                        enabled: free,
                        run: send("fit", id)
                    },
                    {
                        text: "Move to the middle",
                        enabled: free,
                        run: send("centre", id)
                    },
                    ...(single ? [null,
                            {
                                text: "Rotate right",
                                enabled: free,
                                run: turn(90)
                            },
                            {
                                text: "Rotate left",
                                enabled: free,
                                run: turn(-90)
                            },
                            {
                                text: "Flip left and right",
                                enabled: free,
                                run: flip("across")
                            },
                            {
                                text: "Flip top and bottom",
                                enabled: free,
                                run: flip("down")
                            },
                            null,
                            {
                                text: "Copy this place",
                                run: send("copyPlace", id)
                            },
                            {
                                text: "Use the copied place",
                                enabled: free && Backend.placeCopied,
                                run: send("pastePlace", id)
                            }
                        ] : [])]
            },
            {
                text: "Order",
                rows: [
                    {
                        text: "To the front",
                        run: order("front")
                    },
                    {
                        text: "Forward",
                        run: order("forward")
                    },
                    {
                        text: "Backward",
                        run: order("backward")
                    },
                    {
                        text: "To the back",
                        run: order("back")
                    }
                ]
            },
            ...(single ? [item.linked ? {
                        text: "Separate from the " + other + " layout",
                        run: send("unlink", id)
                    } : {
                        text: "Also show in the " + other + " layout",
                        run: send("link", id)
                    }, null,
                    {
                        text: "Copy",
                        run: send("copyItem", id)
                    }
                ] : [null]), ...paste(), ...(about ? [
                    {
                        text: "Filters",
                        rows: [
                            {
                                text: "Copy all",
                                enabled: about.filters.length > 0,
                                run: send("copyFilters", {
                                    source: item.source
                                })
                            },
                            {
                                text: "Paste",
                                enabled: Backend.filtersCopied > 0,
                                run: send("pasteFilters", {
                                    source: item.source
                                })
                            }
                        ]
                    }
                ] : []), null, ...(about?.canInteract ? [
                    {
                        text: "Click in the page",
                        run: send("interact", {
                            source: item.source
                        })
                    }
                ] : []), ...(about?.hasPicture ? [
                    {
                        text: "Save a screenshot",
                        run: send("takeScreenshot", {
                            name: about.name
                        })
                    }
                ] : []),
            {
                text: "Remove from this layout",
                run: send("removeItem", id)
            }
        ];
    }

    function paste(): var {
        return [
            {
                text: "Paste",
                enabled: Backend.itemCopied,
                run: send("pasteItem", {
                    separate: false
                })
            },
            {
                text: "Paste as a separate copy",
                enabled: Backend.itemCopied,
                run: send("pasteItem", {
                    separate: true
                })
            }
        ];
    }

    function preview(): var {
        const zoom = by => send("zoomPreview", {
                by: by
            });
        const isZoomed = Backend.zooms[Backend.layout === "horizontal" ? 0 : 1] > 1;
        const source = Backend.previewsLocked ? [] : Backend.selected ? item(null) : [
            {
                text: "Add a source",
                run: () => Backend.openPage("source")
            },
            ...paste()];
        return [...source, ...(source.length ? [null] : []),
            {
                text: "Zoom in",
                run: zoom(1.25)
            },
            {
                text: "Whole picture",
                enabled: isZoomed,
                run: zoom(0)
            },
            {
                text: "Lock the previews",
                checked: Backend.previewsLocked,
                run: send("lockPreviews", {
                    on: !Backend.previewsLocked
                })
            }
        ];
    }

    function scene(scene: var, rename: var, remove: var): var {
        const id = {
            scene: scene.id
        };
        const move = up => send("moveScene", Object.assign({
                up: up
            }, id));
        return [
            {
                text: "Rename",
                run: rename
            },
            {
                text: "Duplicate",
                run: send("duplicateScene", id)
            },
            null,
            {
                text: "Move up",
                enabled: Backend.scenes[0].id !== scene.id,
                run: move(true)
            },
            {
                text: "Move down",
                enabled: Backend.scenes[Backend.scenes.length - 1].id !== scene.id,
                run: move(false)
            },
            null,
            {
                text: "Delete",
                enabled: Backend.scenes.length > 1,
                run: remove
            }
        ];
    }
}
