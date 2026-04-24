// API communication layer — connects frontend to Rust backend
const API_BASE = window.location.origin;
const GQL_ENDPOINT = `${API_BASE}/graphql`;

async function gql(query, variables = {}) {
  const resp = await fetch(GQL_ENDPOINT, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ query, variables }),
  });
  const json = await resp.json();
  if (json.errors) {
    console.error("GraphQL errors:", json.errors);
    throw new Error(json.errors[0]?.message || "GraphQL error");
  }
  return json.data;
}

const SentinelAPI = {
  async getConfig() {
    const data = await gql(`query { config {
      channels { id name provider apiKeySet baseUrl model contextWindow }
      activeChannelId
      scanDepth detectedPlatform telegramConfigured
      scheduleEnabled scheduleEveryDays scheduleTime scheduleNextRun
      provider apiKeySet baseUrl model contextWindow
    }}`);
    return data.config;
  },

  async addChannel(input) {
    const data = await gql(`mutation A($i: ChannelInputGql!) { addChannel(input: $i) }`, { i: input });
    return data.addChannel;
  },
  async updateChannel(id, input) {
    await gql(`mutation U($id: ID!, $i: ChannelInputGql!) { updateChannel(id: $id, input: $i) }`, { id, i: input });
  },
  async deleteChannel(id) {
    await gql(`mutation D($id: ID!) { deleteChannel(id: $id) }`, { id });
  },
  async setActiveChannel(id) {
    await gql(`mutation S($id: ID!) { setActiveChannel(id: $id) }`, { id });
  },

  async updateConfig(input) {
    await gql(`mutation UpdateConfig($input: ConfigInputGql!) {
      updateConfig(input: $input)
    }`, { input });
  },

  async startScan(depth, prompt) {
    const depthMap = { fast: "QUICK", standard: "STANDARD", deep: "DEEP" };
    const data = await gql(`mutation StartScan($depth: ScanDepthGql!, $prompt: String) {
      startScan(depth: $depth, prompt: $prompt) {
        success scanId error
      }
    }`, { depth: depthMap[depth] || "STANDARD", prompt: prompt || null });
    return data.startScan;
  },

  async stopScan() {
    await gql(`mutation { stopScan }`);
  },

  async getScanStatus() {
    const data = await gql(`query { scanStatus {
      state scanId currentPhase phaseProgress
      findings { id severity confidence category title description
        evidence { sourceCommand observed expected location }
        references recommendation }
      stats { critical high medium low info totalChecks elapsedSeconds }
      error
    }}`);
    return data.scanStatus;
  },

  async getReport() {
    const data = await gql(`query { report {
      scanId score platform scanDate scanDuration
      findings { id severity confidence category title description
        evidence { sourceCommand observed expected location }
        references recommendation }
      summary
      stats { critical high medium low info totalChecks elapsedSeconds }
    }}`);
    return data.report;
  },

  async updateSchedule(input) {
    await gql(`mutation UpdateSchedule($input: ScheduleInputGql!) {
      updateSchedule(input: $input)
    }`, { input });
  },

  async testTelegram() {
    const data = await gql(`mutation { testTelegram }`);
    return data.testTelegram;
  },

  async pollStatus() {
    const resp = await fetch(`${API_BASE}/api/poll`);
    return await resp.json();
  },

  async getUpdates() {
    const resp = await fetch(`${API_BASE}/api/updates`);
    return await resp.json();
  },

  async askQuestion(question, reportContext) {
    const data = await gql(`mutation AskQuestion($question: String!, $reportContext: String!) {
      askQuestion(question: $question, reportContext: $reportContext)
    }`, { question, reportContext });
    return data.askQuestion;
  },
};

window.SentinelAPI = SentinelAPI;
