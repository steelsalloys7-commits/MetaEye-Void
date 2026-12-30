//! Discord slash commands answered with private (ephemeral) embeds.

use std::sync::Arc;

use needle_discord_metacog::card::{Card, FOOTER, MAX_INPUT_CHARS};
use needle_discord_metacog::MetacogAssistantEngine;
use serenity::all::{
    Command, CommandOptionType, CreateCommand, CreateCommandOption, CreateEmbed,
    CreateEmbedFooter, CreateInteractionResponse, CreateInteractionResponseMessage, GatewayIntents,
    Interaction, Ready,
};
use serenity::async_trait;
use serenity::prelude::{Client, Context, EventHandler};

struct Handler(Arc<MetacogAssistantEngine>);

pub fn embed(card: Card) -> CreateEmbed {
    CreateEmbed::new()
        .title(card.title)
        .description(card.body)
        .fields(card.fields.into_iter().map(|(n, v)| (n, v, false)))
        .footer(CreateEmbedFooter::new(FOOTER))
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        let text = CreateCommandOption::new(CommandOptionType::String, "text", "What is on your mind")
            .required(true)
            .max_length(MAX_INPUT_CHARS as u16);
        let commands = vec![
            CreateCommand::new("reflect")
                .description("Get a reflection question")
                .add_option(text),
            CreateCommand::new("help").description("How to use MetaEye"),
        ];
        match Command::set_global_commands(&ctx.http, commands).await {
            Ok(_) => println!("discord: ready as {}", ready.user.name),
            Err(e) => eprintln!("discord: command registration failed: {e}"),
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Command(cmd) = interaction else {
            return;
        };
        let card = match cmd.data.name.as_str() {
            "reflect" => {
                let text = cmd.data.options.first().and_then(|o| o.value.as_str()).unwrap_or("");
                let session = format!("discord:{}:{}", cmd.channel_id, cmd.user.id);
                Card::reflect(&self.0, &session, text)
            }
            _ => Card::help(),
        };
        let message = CreateInteractionResponseMessage::new()
            .embed(embed(card))
            .ephemeral(true);
        let response = CreateInteractionResponse::Message(message);
        if let Err(e) = cmd.create_response(&ctx.http, response).await {
            eprintln!("discord: reply failed: {e}");
        }
    }
}

pub async fn run(token: String, engine: Arc<MetacogAssistantEngine>) {
    // Slash commands need no privileged intents and no message content access.
    let client = Client::builder(token, GatewayIntents::empty())
        .event_handler(Handler(engine))
        .await;
    let result = match client {
        Ok(mut c) => c.start().await,
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        eprintln!("discord: stopped: {e}");
    }
}
