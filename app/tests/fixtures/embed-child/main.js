// Embedded by the embeds fixture: says where it is.
import { View, div } from "gpui-kit";
import { props, checking } from "managr";

export default class Child extends View {
  render() {
    return div().child(`Child in ${props().place}, checking ${checking()}`);
  }
}
