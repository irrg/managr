// A mod that shows what an async read brings: `managr check --wait` draws
// it again once the read has settled, with sample events.
import { View, div } from "gpui-kit";
import { events } from "managr";

export default class Waits extends View {
  init(_props, cx) {
    this.title = "Loading";
    cx.spawn(async (cx) => {
      const now = Date.now() / 1000;
      const list = await events(now - 3600, now + 86400);
      this.title = list.map((e) => e.title).join(", ");
      cx.notify();
    });
  }

  render() {
    return div().child(this.title);
  }
}
