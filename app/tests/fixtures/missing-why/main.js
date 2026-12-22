import { View, div } from "gpui-kit";

export default class MissingWhy extends View {
  render() {
    return div().child("fine, but its capability has no why");
  }
}
