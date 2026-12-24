// A host: draws the mod named in its props (`child`, else embed-child)
// with Mod(), as the rail and popovers draw theirs.
import { View, div } from "gpui-kit";
import { Mod } from "managr-ui";
import { props } from "managr";

export default class Embeds extends View {
  render() {
    const child = props().child ?? "embed-child";
    return div().child("Host").child(Mod(child, "child", JSON.stringify({ place: "popover", size: "card", width: 200, height: 0 })));
  }
}
