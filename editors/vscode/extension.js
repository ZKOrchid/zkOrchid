const { LanguageClient } = require("vscode-languageclient/node");
const { workspace } = require("vscode");
let client;
exports.activate = async (context) => {
  const command = workspace.getConfiguration("zkorchid").get("serverPath");
  client = new LanguageClient(
    "zkorchid",
    "zkOrchid",
    { command, args: ["lsp"] },
    {
      documentSelector: [
        { language: "zkorchid", scheme: "file" },
        { language: "zkorchid", scheme: "untitled" },
      ],
    },
  );
  context.subscriptions.push(client);
  await client.start();
};
exports.deactivate = () => client?.stop();
