// Legacy mouse-control regression suites explicitly opt into the full UI.
// compact-native-smoke tests the untouched default UI separately.
export async function fullUi(page) {
  await page.waitForSelector(".app-shell");
  if (await page.locator(".app-shell.compact-ui").count())
    await page.keyboard.press("Control+Shift+h");
  await page.waitForSelector(".app-shell.full-ui");
}
