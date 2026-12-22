import { View, div } from "gpui-kit";

export default class Throws extends View {
  render() {
    throw new Error("the view broke on purpose");
  }
}
