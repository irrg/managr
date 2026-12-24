// Embedded by the embeds fixture: never finishes loading.
import { View, div } from "gpui-kit";

for (;;) {}

export default class Loops extends View {
  render() {
    return div();
  }
}
