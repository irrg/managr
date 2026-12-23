// A mod that imports Managr's shared building blocks by a
// bare name. Managr writes `managr/ui.js` beside it before it loads.
import { View, div } from "gpui-kit";
import { row, card } from "managr/ui";

export default class UiImport extends View {
  render() {
    return card(row("Wi-Fi", "Home"), row("Signal", "-52 dBm"));
  }
}
