# PRD 10: Model Context Protocol

To enable LLMs to function effectively as agents, their capabilities must extend beyond multimodal generation. Interaction with the external environment is necessary, including access to current data, utilization of external software, and execution of specific operational tasks. The Model Context Protocol (MCP) addresses this need by providing a standardized interface for LLMs to interface with external resources. This protocol serves as a key mechanism to facilitate consistent and predictable integration.

## MCP Pattern Overview

Imagine a universal adapter that allows any LLM to plug into any external system, database, or tool without a custom integration for each one. That's essentially what the Model Context Protocol (MCP) is. It's an open standard designed to standardize how LLMs like Gemini, OpenAI's GPT models, Mixtral, and Claude communicate with external applications, data sources, and tools. Think of it as a universal connection mechanism that simplifies how LLMs obtain context, execute actions, and interact with various systems.

MCP operates on a client-server architecture. It defines how different elements—data (referred to as resources), interactive templates (which are essentially prompts), and actionable functions (known as tools)—are exposed by an MCP server. These are then consumed by an MCP client, which could be an LLM host application or an AI agent itself. This standardized approach dramatically reduces the complexity of integrating LLMs into diverse operational environments.

However, MCP is a contract for an "agentic interface," and its effectiveness depends heavily on the design of the underlying APIs it exposes. There is a risk that developers simply wrap pre-existing, legacy APIs without modification, which can be suboptimal for an agent. For example, if a ticketing system's API only allows retrieving full ticket details one by one, an agent asked to summarize high-priority tickets will be slow and inaccurate at high volumes. To be truly effective, the underlying API should be improved with deterministic features like filtering and sorting to help the non-deterministic agent work efficiently. This highlights that agents do not magically replace deterministic workflows; they often require stronger deterministic support to succeed.

Furthermore, MCP can wrap an API whose input or output is still not inherently understandable by the agent. An API is only useful if its data format is agent-friendly, a guarantee that MCP itself does not enforce. For instance, creating an MCP server for a document store that returns files as PDFs is mostly useless if the consuming agent cannot parse PDF content. The better approach would be to first create an API that returns a textual version of the document, such as Markdown, which the agent can actually read and process. This demonstrates that developers must consider not just the connection, but the nature of the data being exchanged to ensure true compatibility.

---

## MCP vs. Tool Function Calling

The Model Context Protocol (MCP) and tool function calling are distinct mechanisms that enable LLMs to interact with external capabilities (including tools) and execute actions. While both serve to extend LLM capabilities beyond text generation, they differ in their approach and level of abstraction.

Tool function calling can be thought of as a direct request from an LLM to a specific, pre-defined tool or function. Note that in this context we use the words "tool" and "function" interchangeably. This interaction is characterized by a one-to-one communication model, where the LLM formats a request based on its understanding of a user's intent requiring external action. The application code then executes this request and returns the result to the LLM. This process is often proprietary and varies across different LLM providers.

In contrast, the Model Context Protocol (MCP) operates as a standardized interface for LLMs to discover, communicate with, and utilize external capabilities. It functions as an open protocol that facilitates interaction with a wide range of tools and systems, aiming to establish an ecosystem where any compliant tool can be accessed by any compliant LLM. This fosters interoperability, composability and reusability across different systems and implementations. By adopting a federated model, we significantly improve interoperability and unlock the value of existing assets. This strategy allows us to bring disparate and legacy services into a modern ecosystem simply by wrapping them in an MCP-compliant interface. These services continue to operate independently, but can now be composed into new applications and workflows, with their collaboration orchestrated by LLMs. This fosters agility and reusability without requiring costly rewrites of foundational systems.

Here's a breakdown of the fundamental distinctions between MCP and tool function calling:

| Feature | Tool Function Calling | Model Context Protocol (MCP) |
|---------|---------------------|------------------------------|
| **Standardization** | Proprietary and vendor-specific | An open, standardized protocol |
| **Scope** | A direct mechanism for an LLM to request execution of a specific function | A broader framework for how LLMs and external tools discover and communicate |
| **Architecture** | A one-to-one interaction between the LLM and the application tool-handling logic | A client-server architecture where LLM-powered applications can connect to various MCP servers |
| **Discovery** | The LLM is explicitly told which tools are available within the context | Enables dynamic discovery of available tools |
| **Reusability** | Tool integrations are often tightly coupled with the specific application | Promotes reusable, standalone MCP servers |

Think of tool function calling as giving an AI a specific set of custom-built tools, like a particular wrench and screwdriver. This is efficient for a workshop with a fixed set of tasks. MCP, on the other hand, is like creating a universal, standardized power outlet system. It doesn't provide the tools itself, but it allows any compliant tool from any manufacturer to plug in and work, enabling a dynamic and ever-expanding workshop.

In short, function calling provides direct access to a few specific functions, while MCP is the standardized communication framework that lets LLMs discover and use a vast range of external resources. For simple applications, specific tools are enough; for complex, interconnected AI systems that need to adapt, a universal standard like MCP is essential.

---

## Additional Considerations for MCP

While MCP presents a powerful framework, a thorough evaluation requires considering several crucial aspects:

- **Tool vs. Resource vs. Prompt**: It's important to understand the specific roles of these components. A resource is static data (e.g., a PDF file, a database record). A tool is an executable function that performs an action (e.g., sending an email, querying an API). A prompt is a template that guides the LLM in how to interact with a resource or tool.

- **Discoverability**: A key advantage of MCP is that an MCP client can dynamically query a server to learn what tools and resources it offers. This "just-in-time" discovery mechanism is powerful for agents that need to adapt to new capabilities without being redeployed.

- **Security**: Exposing tools and data via any protocol requires robust security measures. An MCP implementation must include authentication and authorization.

- **Implementation**: While MCP is an open standard, its implementation can be complex. Providers like Anthropic or FastMCP offer SDKs that abstract away much of the boilerplate code.

- **Error Handling**: A comprehensive error-handling strategy is critical. The protocol must define how errors are communicated back to the LLM.

- **Local vs. Remote Server**: MCP servers can be deployed locally or remotely. Local servers offer speed and security with sensitive data.

- **Transportation Mechanism**: For local interactions, it uses JSON-RPC over STDIO. For remote connections, it leverages Streamable HTTP and Server-Sent Events (SSE).

---

## How MCP Works

The Model Context Protocol uses a client-server model:

1. **Large Language Model (LLM)**: The core intelligence that processes user requests and decides when to access external information.
2. **MCP Client**: An application or wrapper around the LLM that translates intent into formal requests conforming to MCP standard.
3. **MCP Server**: The gateway to the external world, exposing tools, resources, and prompts.
4. **Optional Third-Party Service**: The actual external tool, application, or data source.

**Interaction Flow**:
1. **Discovery**: The MCP Client queries the server to learn its capabilities.
2. **Request Formulation**: The LLM determines it needs to use a discovered tool.
3. **Client Communication**: The MCP Client sends a standardized call to the server.
4. **Server Execution**: The server executes the specified action.
5. **Response and Context Update**: Results are returned to the LLM.

---

## Practical Applications & Use Cases

- **Database Integration**: MCP allows LLMs to access structured data in databases like Google BigQuery.
- **Generative Media Orchestration**: Integrating with Imagen, Veo, Chirp 3 HD, and Lyria for content creation.
- **External API Interaction**: Fetching live weather data, stock prices, or interacting with CRM systems.
- **Reasoning-Based Information Extraction**: Extracting precise information from complex documents.
- **Custom Tool Development**: Building specialized internal functions accessible via MCP.
- **Complex Workflow Orchestration**: Orchestrating multi-step workflows across different services.
- **IoT Device Control**: Natural language control of smart home devices.
- **Financial Services Automation**: Trading platforms and compliance systems.

---

## Hands-On Code Example with ADK

### Agent Setup with MCPToolset

```python
import os
from google.adk.agents import LlmAgent
from google.adk.tools.mcp_tool.mcp_toolset import MCPToolset, StdioServerParameters

TARGET_FOLDER_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mcp_managed_files")
os.makedirs(TARGET_FOLDER_PATH, exist_ok=True)

root_agent = LlmAgent(
    model='gemini-2.0-flash',
    name='filesystem_assistant_agent',
    instruction=(
        'Help the user manage their files. You can list files, read files, and write files. '
        f'You are operating in the following directory: {TARGET_FOLDER_PATH}'
    ),
    tools=[
        MCPToolset(
            connection_params=StdioServerParameters(
                command='npx',
                args=[
                    "-y",
                    "@modelcontextprotocol/server-filesystem",
                    TARGET_FOLDER_PATH,
                ],
            ),
        )
    ],
)
```

### Creating an MCP Server with FastMCP

```python
# fastmcp_server.py
from fastmcp import FastMCP

mcp_server = FastMCP()

@mcp_server.tool
def greet(name: str) -> str:
    """
    Generates a personalized greeting.
    """
    return f"Hello, {name}! Nice to meet you."

if __name__ == "__main__":
    mcp_server.run(
        transport="http",
        host="127.0.0.1",
        port=8000
    )
```

### Consuming the FastMCP Server with ADK Agent

```python
# agent.py
from google.adk.agents import LlmAgent
from google.adk.tools.mcp_tool.mcp_toolset import MCPToolset, HttpServerParameters

FASTMCP_SERVER_URL = "http://localhost:8000"

root_agent = LlmAgent(
    model='gemini-2.0-flash',
    name='fastmcp_greeter_agent',
    instruction='You are a friendly assistant that can greet people by their name. Use the "greet" tool.',
    tools=[
        MCPToolset(
            connection_params=HttpServerParameters(
                url=FASTMCP_SERVER_URL,
            ),
            tool_filter=['greet']
        )
    ],
)
```

---

## At a Glance

### What

To function as effective agents, LLMs must move beyond simple text generation. They require the ability to interact with the external environment to access current data and utilize external software. Without a standardized communication method, each integration becomes a custom, complex, and non-reusable effort.

### Why

The Model Context Protocol (MCP) offers a standardized solution by acting as a universal interface between LLMs and external systems. It establishes an open protocol that defines how external capabilities are discovered and used. This fosters an ecosystem of interoperable and reusable components, dramatically simplifying the development of complex agentic workflows.

### Rule of Thumb

Use MCP when building complex, scalable, or enterprise-grade agentic systems that need to interact with a diverse set of external tools, data sources, and APIs. It is ideal when interoperability between different LLMs and tools is a priority.

---

## Visual Summary

**Model Context Protocol**: A standardized client-server architecture enabling LLMs to discover and interact with external tools, resources, and prompts through a universal interface.

---

## Key Takeaways

- **MCP** is an open standard facilitating standardized communication between LLMs and external applications.
- It employs a **client-server architecture** for exposing and consuming resources, prompts, and tools.
- **ADK** supports both utilizing existing MCP servers and exposing ADK tools via MCP.
- **FastMCP** simplifies MCP server development in Python.
- MCP enables LLMs to interact with databases, manage generative media workflows, control IoT devices, and automate financial services.

---

## Conclusion

The Model Context Protocol (MCP) is an open standard that facilitates communication between Large Language Models and external systems. It employs a client-server architecture, enabling LLMs to access resources, utilize prompts, and execute actions through standardized tools. MCP allows LLMs to interact with databases, manage generative media workflows, control IoT devices, and automate financial services. Practical examples demonstrate setting up agents to communicate with MCP servers, including filesystem servers and servers built with FastMCP.

---

## References

1. [Model Context Protocol (MCP) Documentation](https://google.github.io/adk-docs/mcp/)
2. [FastMCP Documentation](https://github.com/jlowin/fastmcp)
3. [MCP Tools for Genmedia Services](https://google.github.io/adk-docs/mcp/#mcp-servers-for-google-cloud-genmedia)
4. [MCP Toolbox for Databases](https://google.github.io/adk-docs/mcp/databases/)
