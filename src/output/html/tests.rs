use super::*;

#[test]
fn markup_in_names_is_shown_as_text() {
    assert_eq!(escaped("<b a='1' c=\"2\">&"), "&lt;b a=&#39;1&#39; c=&quot;2&quot;&gt;&amp;");
}
