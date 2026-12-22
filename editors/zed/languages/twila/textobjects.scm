(function_declaration body: (block "{" (_)* @function.inside "}")) @function.around
(on_declaration body: (block "{" (_)* @function.inside "}")) @function.around
(view_declaration body: (block "{" (_)* @function.inside "}")) @function.around
(test_declaration body: (block "{" (_)* @function.inside "}")) @function.around
(function_signature) @function.around

(_ body: (member_block "{" (_)* @class.inside "}")) @class.around
(_ body: (body "{" (_)* @class.inside "}")) @class.around
(_ body: (enum_body "{" (_)* @class.inside "}")) @class.around
(_ body: (interface_body "{" (_)* @class.inside "}")) @class.around

[(comment) (doc_comment)]+ @comment.around
