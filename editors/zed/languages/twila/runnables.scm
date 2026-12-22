; `test "..." { }`: the filter is the text up to an escape or `{value}`.
((test_declaration
  "test" @run
  name: (string . (string_content) @name)) @_test
  (#set! tag twila-test))

((app_declaration "app" @run) @_app
  (#set! tag twila-app))
