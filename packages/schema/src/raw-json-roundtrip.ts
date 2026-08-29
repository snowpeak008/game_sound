import { readFile } from "node:fs/promises";

const fixturePath = process.argv[2];
if (!fixturePath) throw new Error("A JSON fixture path is required.");

process.stdout.write(JSON.stringify(JSON.parse(await readFile(fixturePath, "utf8"))));
